//! 재료 한 장을 만드는 ComfyUI 워크플로. 재료 실험에서 검증한 설정을 그대로 쓴다.
//! 흰 캔버스 → Qwen-Image-Edit-2511(GGUF Q4 + Lightning 4단계)로 꽃 그리기
//! → BiRefNet Matting으로 배경 제거 → 투명 PNG로 저장.

use comfy::qwen::{IMAGE_NODE, edit_nodes};
use serde_json::Value;

/// 워크플로(모델·설정) 버전. 목록 파일에 함께 기록한다. 모델이나 설정을 바꾸면 올린다
pub const WORKFLOW_VERSION: &str = "qwen-image-edit-2511-q4km-lightning4+birefnet-matting/1";

/// 결과 이미지를 저장하는 노드 번호. `wait_for_output`에 넘긴다
pub const SAVE_NODE: &str = "20";

// 배경 제거 모델 파일 (재료 만들기에만 쓴다)
pub const MATTING: &str = "Matting.safetensors";

/// `canvas`(업로드한 흰 캔버스 이름)에 `prompt`대로 꽃을 그리고 배경을 지우는 워크플로
pub fn asset_workflow(canvas: &str, prompt: &str, seed: u64) -> Value {
    // 1~15: Qwen-Image-Edit-2511 편집 (사진화 워커와 같은 모델·설정, comfy::qwen)
    let mut workflow = edit_nodes(canvas, prompt, seed);
    // 16~20: 배경 제거 후 알파를 붙여 저장
    let rest = serde_json::json!({
        "16": { "class_type": "LoadRembgByBiRefNetModel", "inputs": { "model": MATTING, "device": "AUTO", "dtype": "float16" } },
        "17": { "class_type": "RembgByBiRefNet", "inputs": { "model": ["16", 0], "images": [IMAGE_NODE, 0] } },
        // JoinImageWithAlpha는 마스크를 뒤집어 알파로 쓰므로 먼저 뒤집는다 (꽃 = 불투명)
        "18": { "class_type": "InvertMask", "inputs": { "mask": ["17", 1] } },
        "19": { "class_type": "JoinImageWithAlpha", "inputs": { "image": [IMAGE_NODE, 0], "alpha": ["18", 0] } },
        SAVE_NODE: { "class_type": "SaveImage", "inputs": { "images": ["19", 0], "filename_prefix": "posy_asset" } }
    });
    if let Value::Object(rest) = rest {
        workflow.extend(rest);
    }
    Value::Object(workflow)
}

#[cfg(test)]
mod tests {
    use super::*;
    use comfy::qwen::{CLIP, LORA, UNET, VAE};

    fn workflow() -> Value {
        asset_workflow("white.png", "a single red rose", 42)
    }

    // 노드 번호로 노드를 찾는다
    fn node<'a>(wf: &'a Value, id: &str) -> &'a Value {
        &wf[id]
    }

    // class_type이 같은 첫 노드
    fn find<'a>(wf: &'a Value, class: &str) -> &'a Value {
        wf.as_object()
            .unwrap()
            .values()
            .find(|n| n["class_type"] == class)
            .unwrap_or_else(|| panic!("{class} 노드가 없다"))
    }

    #[test]
    fn puts_canvas_prompt_and_seed_where_they_belong() {
        let wf = workflow();
        assert_eq!(find(&wf, "LoadImage")["inputs"]["image"], "white.png");
        assert_eq!(find(&wf, "KSampler")["inputs"]["seed"], 42);
        // 긍정 프롬프트는 하나, 부정 프롬프트는 빈 문자열
        let prompts: Vec<&str> = wf
            .as_object()
            .unwrap()
            .values()
            .filter(|n| n["class_type"] == "TextEncodeQwenImageEditPlus")
            .map(|n| n["inputs"]["prompt"].as_str().unwrap())
            .collect();
        assert!(
            prompts.contains(&"a single red rose") && prompts.contains(&""),
            "{prompts:?}"
        );
    }

    #[test]
    fn uses_the_models_validated_in_the_experiment() {
        let wf = workflow();
        assert_eq!(find(&wf, "UnetLoaderGGUF")["inputs"]["unet_name"], UNET);
        assert_eq!(find(&wf, "CLIPLoader")["inputs"]["clip_name"], CLIP);
        assert_eq!(find(&wf, "VAELoader")["inputs"]["vae_name"], VAE);
        assert_eq!(
            find(&wf, "LoraLoaderModelOnly")["inputs"]["lora_name"],
            LORA
        );
        let sampler = &find(&wf, "KSampler")["inputs"];
        assert_eq!(
            (sampler["steps"].as_u64(), sampler["cfg"].as_f64()),
            (Some(4), Some(1.0))
        );
    }

    #[test]
    fn removes_the_background_and_saves_with_alpha() {
        let wf = workflow();
        assert_eq!(
            find(&wf, "LoadRembgByBiRefNetModel")["inputs"]["model"],
            MATTING
        );
        // 저장 노드는 알파를 합친 이미지를 받는다
        let save = node(&wf, SAVE_NODE);
        assert_eq!(save["class_type"], "SaveImage");
        let joined = save["inputs"]["images"][0].as_str().unwrap();
        assert_eq!(node(&wf, joined)["class_type"], "JoinImageWithAlpha");
        // 알파는 BiRefNet 마스크를 뒤집은 것 (ComfyUI의 JoinImageWithAlpha가 다시 뒤집는다)
        let alpha = node(&wf, joined)["inputs"]["alpha"][0].as_str().unwrap();
        assert_eq!(node(&wf, alpha)["class_type"], "InvertMask");
    }

    #[test]
    fn every_link_points_to_an_existing_node() {
        // ["노드번호", 출력번호] 꼴의 연결이 모두 실제 노드를 가리켜야 한다 (번호 오타 방지)
        let wf = workflow();
        let nodes = wf.as_object().unwrap();
        for (id, n) in nodes {
            for (name, input) in n["inputs"].as_object().unwrap() {
                if let Some([target, Value::Number(_)]) = input.as_array().map(Vec::as_slice) {
                    let target = target.as_str().unwrap();
                    assert!(
                        nodes.contains_key(target),
                        "노드 {id}의 {name}이 없는 노드 {target}를 가리킨다"
                    );
                }
            }
        }
    }
}
