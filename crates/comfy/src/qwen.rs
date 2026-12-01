//! Qwen-Image-Edit-2511 편집 워크플로의 공통 부분. 재료 만들기(assets)와 사진화(worker)가 같은 모델·설정을 쓴다.
//! GGUF Q4 + Lightning 4단계 LoRA, 공식 템플릿의 turbo 설정이다(재료 실험과 Phase 4 사진화 실험에서 검증).

use serde_json::{Map, Value};

// 데스크톱 ComfyUI에 설치된 모델 파일
pub const UNET: &str = "qwen-image-edit-2511-Q4_K_M.gguf";
pub const CLIP: &str = "qwen_2.5_vl_7b_fp8_scaled.safetensors";
pub const VAE: &str = "qwen_image_vae.safetensors";
pub const LORA: &str = "Qwen-Image-Edit-2511-Lightning-4steps-V1.0-bf16.safetensors";

/// 편집 결과 이미지가 나오는 노드 번호. 뒤에 저장·배경 제거 노드를 이어 붙인다
pub const IMAGE_NODE: &str = "15";

/// 업로드한 `image`를 `prompt`대로 고치는 노드 1~15. 노드 16부터는 쓰는 쪽이 붙인다
pub fn edit_nodes(image: &str, prompt: &str, seed: u64) -> Map<String, Value> {
    // json!: JSON을 그대로 적는다. 연결은 ["노드번호", 출력번호] 꼴이다
    let nodes = serde_json::json!({
        "1": { "class_type": "UnetLoaderGGUF", "inputs": { "unet_name": UNET } },
        "2": { "class_type": "CLIPLoader", "inputs": { "clip_name": CLIP, "type": "qwen_image", "device": "default" } },
        "3": { "class_type": "VAELoader", "inputs": { "vae_name": VAE } },
        "4": { "class_type": "LoadImage", "inputs": { "image": image } },
        "5": { "class_type": "FluxKontextImageScale", "inputs": { "image": ["4", 0] } },
        "6": { "class_type": "ModelSamplingAuraFlow", "inputs": { "model": ["1", 0], "shift": 3.1 } },
        "7": { "class_type": "CFGNorm", "inputs": { "model": ["6", 0], "strength": 1 } },
        "8": { "class_type": "LoraLoaderModelOnly", "inputs": { "model": ["7", 0], "lora_name": LORA, "strength_model": 1 } },
        "9": { "class_type": "TextEncodeQwenImageEditPlus", "inputs": { "clip": ["2", 0], "vae": ["3", 0], "image1": ["5", 0], "prompt": prompt } },
        "10": { "class_type": "TextEncodeQwenImageEditPlus", "inputs": { "clip": ["2", 0], "vae": ["3", 0], "image1": ["5", 0], "prompt": "" } },
        "11": { "class_type": "FluxKontextMultiReferenceLatentMethod", "inputs": { "conditioning": ["9", 0], "reference_latents_method": "index_timestep_zero" } },
        "12": { "class_type": "FluxKontextMultiReferenceLatentMethod", "inputs": { "conditioning": ["10", 0], "reference_latents_method": "index_timestep_zero" } },
        "13": { "class_type": "VAEEncode", "inputs": { "pixels": ["5", 0], "vae": ["3", 0] } },
        "14": { "class_type": "KSampler", "inputs": {
            "model": ["8", 0], "positive": ["11", 0], "negative": ["12", 0], "latent_image": ["13", 0],
            "seed": seed, "steps": 4, "cfg": 1.0, "sampler_name": "euler", "scheduler": "simple", "denoise": 1
        } },
        IMAGE_NODE: { "class_type": "VAEDecode", "inputs": { "samples": ["14", 0], "vae": ["3", 0] } }
    });
    // json!으로 만든 값은 Value라서, 안의 객체(Map)를 꺼내 돌려준다. 쓰는 쪽이 노드를 더 넣는다
    match nodes {
        Value::Object(map) => map,
        _ => unreachable!("json!({{...}})는 객체다"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn nodes() -> Map<String, Value> {
        edit_nodes("guide.png", "make it a photo", 42)
    }

    // class_type이 같은 노드들
    fn all<'a>(nodes: &'a Map<String, Value>, class: &str) -> Vec<&'a Value> {
        nodes
            .values()
            .filter(|n| n["class_type"] == class)
            .collect()
    }

    #[test]
    fn puts_the_image_prompt_and_seed_where_they_belong() {
        let n = nodes();
        assert_eq!(all(&n, "LoadImage")[0]["inputs"]["image"], "guide.png");
        assert_eq!(all(&n, "KSampler")[0]["inputs"]["seed"], 42);
        // 긍정 프롬프트 하나, 부정 프롬프트는 빈 문자열
        let prompts: Vec<&str> = all(&n, "TextEncodeQwenImageEditPlus")
            .iter()
            .map(|n| n["inputs"]["prompt"].as_str().unwrap())
            .collect();
        assert_eq!(prompts.len(), 2);
        assert!(prompts.contains(&"make it a photo") && prompts.contains(&""));
    }

    #[test]
    fn uses_the_validated_models_and_four_steps() {
        let n = nodes();
        assert_eq!(all(&n, "UnetLoaderGGUF")[0]["inputs"]["unet_name"], UNET);
        assert_eq!(all(&n, "CLIPLoader")[0]["inputs"]["clip_name"], CLIP);
        assert_eq!(all(&n, "VAELoader")[0]["inputs"]["vae_name"], VAE);
        assert_eq!(
            all(&n, "LoraLoaderModelOnly")[0]["inputs"]["lora_name"],
            LORA
        );
        let sampler = &all(&n, "KSampler")[0]["inputs"];
        assert_eq!(
            (sampler["steps"].as_u64(), sampler["cfg"].as_f64()),
            (Some(4), Some(1.0))
        );
    }

    #[test]
    fn ends_with_a_decoded_image_and_every_link_is_inside() {
        let n = nodes();
        assert_eq!(n.len(), 15);
        assert_eq!(n[IMAGE_NODE]["class_type"], "VAEDecode");
        for (id, node) in &n {
            for (name, input) in node["inputs"].as_object().unwrap() {
                if let Some([target, Value::Number(_)]) = input.as_array().map(Vec::as_slice) {
                    let target = target.as_str().unwrap();
                    assert!(
                        n.contains_key(target),
                        "노드 {id}의 {name}이 없는 노드 {target}를 가리킨다"
                    );
                }
            }
        }
    }
}
