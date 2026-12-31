//! FLUX 3 Image Klein으로 사진을 그리는 워크플로의 공통 부분. 본보기 그림 없이 글만 준다.
//! 모델 파일과 설정은 데스크톱(VRAM 8GB)에서 시험한 그대로다(ADR-0025).

use serde_json::{Map, Value};

// 데스크톱 ComfyUI에 설치된 모델 파일
pub const UNET: &str = "flux3-image-klein-bf16.safetensors";
pub const CLIP: &str = "qwen3vl_4b_int8_convrot.safetensors";
pub const VAE: &str = "flux2-vae.safetensors";

/// 사진의 크기(px)와 그리는 단계 수. 크기는 밑그림(800×1000)과 같은 4:5라 밑그림에서 잰 자리 표가 그대로 맞는다
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Quality {
    pub width: u32,
    pub height: u32,
    pub steps: u32,
}

/// 고른 꽃다발의 큰 사진. 데스크톱에서 한 장에 30초쯤
pub const FULL: Quality = Quality {
    width: 896,
    height: 1120,
    steps: 16,
};

/// 모양 고르는 화면의 작은 사진. 한 장에 9초쯤. 글과 seed가 같으면 큰 사진과 거의 같은 꽃다발이 나온다(ADR-0026)
pub const DRAFT: Quality = Quality {
    width: 640,
    height: 800,
    steps: 6,
};

/// 완성된 이미지가 나오는 노드 번호. 뒤에 저장 노드를 이어 붙인다
pub const IMAGE_NODE: &str = "8";

/// `prompt`(글과 자리 표)대로 사진 한 장을 그리는 노드 1~8. 저장 노드는 쓰는 쪽이 붙인다
pub fn photo_nodes(prompt: &str, seed: u64, quality: Quality) -> Map<String, Value> {
    let Quality {
        width,
        height,
        steps,
    } = quality;
    let nodes = serde_json::json!({
        // fp8_e4m3fn: 모델을 8비트로 줄여 올린다. 그래야 8GB 그래픽카드에 들어간다
        "1": { "class_type": "UNETLoader", "inputs": { "unet_name": UNET, "weight_dtype": "fp8_e4m3fn" } },
        "2": { "class_type": "CLIPLoader", "inputs": { "clip_name": CLIP, "type": "flux3", "device": "default" } },
        "3": { "class_type": "VAELoader", "inputs": { "vae_name": VAE } },
        "4": { "class_type": "CLIPTextEncode", "inputs": { "clip": ["2", 0], "text": prompt } },
        "5": { "class_type": "CLIPTextEncode", "inputs": { "clip": ["2", 0], "text": "" } },
        "6": { "class_type": "EmptyFlux2LatentImage", "inputs": { "width": width, "height": height, "batch_size": 1 } },
        "7": { "class_type": "KSampler", "inputs": {
            "model": ["1", 0], "positive": ["4", 0], "negative": ["5", 0], "latent_image": ["6", 0],
            "seed": seed, "steps": steps, "cfg": 1.0, "sampler_name": "euler", "scheduler": "simple", "denoise": 1
        } },
        IMAGE_NODE: { "class_type": "VAEDecode", "inputs": { "samples": ["7", 0], "vae": ["3", 0] } }
    });
    match nodes {
        Value::Object(map) => map,
        _ => unreachable!("json!({{...}})는 객체다"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn nodes() -> Map<String, Value> {
        photo_nodes("Exactly ten red roses", 42, FULL)
    }

    // class_type이 같은 노드들
    fn all<'a>(nodes: &'a Map<String, Value>, class: &str) -> Vec<&'a Value> {
        nodes
            .values()
            .filter(|n| n["class_type"] == class)
            .collect()
    }

    #[test]
    fn puts_the_text_and_seed_where_they_belong() {
        let n = nodes();
        assert_eq!(all(&n, "KSampler")[0]["inputs"]["seed"], 42);
        // 그릴 글 하나, 피할 글은 빈 문자열
        let texts: Vec<&str> = all(&n, "CLIPTextEncode")
            .iter()
            .map(|n| n["inputs"]["text"].as_str().unwrap())
            .collect();
        assert_eq!(texts.len(), 2);
        assert!(texts.contains(&"Exactly ten red roses") && texts.contains(&""));
        // 본보기 그림을 쓰지 않는다
        assert!(all(&n, "LoadImage").is_empty());
    }

    #[test]
    fn uses_the_tested_models_and_settings() {
        let n = nodes();
        let unet = &all(&n, "UNETLoader")[0]["inputs"];
        assert_eq!(unet["unet_name"], UNET);
        assert_eq!(unet["weight_dtype"], "fp8_e4m3fn");
        let clip = &all(&n, "CLIPLoader")[0]["inputs"];
        assert_eq!(
            (&clip["clip_name"], &clip["type"]),
            (&CLIP.into(), &"flux3".into())
        );
        assert_eq!(all(&n, "VAELoader")[0]["inputs"]["vae_name"], VAE);
        let sampler = &all(&n, "KSampler")[0]["inputs"];
        // 8단계는 두 배 빠르지만, 확대하면 어두운 곳에 가는 격자무늬가 보였다
        assert_eq!(
            (sampler["steps"].as_u64(), sampler["cfg"].as_f64()),
            (Some(16), Some(1.0))
        );
    }

    #[test]
    fn the_photo_has_the_sketch_s_proportions() {
        // 자리 표는 밑그림(4:5)에서 잰 비율이다. 사진의 가로세로가 다르면 꽃이 찌그러진다
        for (quality, expected) in [(FULL, (896, 1120)), (DRAFT, (640, 800))] {
            let n = photo_nodes("roses", 42, quality);
            let size = &all(&n, "EmptyFlux2LatentImage")[0]["inputs"];
            let (w, h) = (
                size["width"].as_u64().unwrap(),
                size["height"].as_u64().unwrap(),
            );
            assert_eq!((w, h), expected);
            assert_eq!(w * 5, h * 4);
        }
    }

    #[test]
    fn a_draft_differs_from_the_big_photo_only_in_size_and_steps() {
        // 글, seed, 모델까지 같아야 작은 사진에서 고른 모습 그대로 큰 사진이 나온다
        let (big, mut small) = (nodes(), photo_nodes("Exactly ten red roses", 42, DRAFT));
        assert_eq!(all(&small, "KSampler")[0]["inputs"]["steps"], 6);
        for (id, node) in &mut small {
            for name in ["steps", "width", "height"] {
                if node["inputs"].get(name).is_some() {
                    node["inputs"][name] = big[id]["inputs"][name].clone();
                }
            }
        }
        assert_eq!(small, big);
    }

    #[test]
    fn ends_with_a_decoded_image_and_every_link_is_inside() {
        let n = nodes();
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
