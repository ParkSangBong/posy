//! 사진화 ComfyUI 워크플로: 밑그림 → Qwen-Image-Edit-2511 편집(재료 만들기와 같은 노드 1~15) → 저장.
//! Phase 4 사진화 실험(24장 중 23장 정확)과 같은 설정이다.

use comfy::qwen::{IMAGE_NODE, edit_nodes};
use serde_json::Value;

/// 사진화 워크플로(모델·설정) 버전. 사진과 함께 저장한다. 모델·설정·프롬프트 틀을 바꾸면 올린다
pub const WORKFLOW_VERSION: &str = "qwen-image-edit-2511-q4km-lightning4/photo-3";

/// 각도 사진(정면 사진을 다른 각도로 다시 그리기) 버전. 워크플로는 같고 입력과 프롬프트가 다르다
pub const ANGLE_WORKFLOW_VERSION: &str = "qwen-image-edit-2511-q4km-lightning4/angle-1";

/// 사진을 저장하는 노드 번호. `wait_for_output`에 넘긴다
pub const SAVE_NODE: &str = "16";

/// 업로드한 밑그림 `guide`를 `prompt`대로 사진처럼 바꿔 저장하는 워크플로
pub fn photo_workflow(guide: &str, prompt: &str, seed: u64) -> Value {
    // 1~15: Qwen 편집 (comfy::qwen, 재료 만들기와 같은 모델·설정)
    let mut workflow = edit_nodes(guide, prompt, seed);
    // 16: 편집 결과를 그대로 저장 (사진은 배경까지 있는 그대로)
    workflow.insert(
        SAVE_NODE.to_string(),
        serde_json::json!({
            "class_type": "SaveImage",
            "inputs": { "images": [IMAGE_NODE, 0], "filename_prefix": "posy_photo" }
        }),
    );
    Value::Object(workflow)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn workflow() -> Value {
        photo_workflow("guide-Ab3dE6gH9k.png", "make it a photo", 1234)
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
    fn edits_the_uploaded_guide_with_the_prompt_and_seed() {
        let wf = workflow();
        assert_eq!(
            find(&wf, "LoadImage")["inputs"]["image"],
            "guide-Ab3dE6gH9k.png"
        );
        assert_eq!(find(&wf, "KSampler")["inputs"]["seed"], 1234);
        let prompts: Vec<&str> = wf
            .as_object()
            .unwrap()
            .values()
            .filter(|n| n["class_type"] == "TextEncodeQwenImageEditPlus")
            .map(|n| n["inputs"]["prompt"].as_str().unwrap())
            .collect();
        assert!(prompts.contains(&"make it a photo"), "{prompts:?}");
    }

    #[test]
    fn saves_the_edited_image_without_removing_the_background() {
        // 사진은 배경까지 있는 그대로 저장한다 (재료와 달리 배경 제거 노드가 없다)
        let wf = workflow();
        let save = &wf[SAVE_NODE];
        assert_eq!(save["class_type"], "SaveImage");
        assert_eq!(save["inputs"]["images"][0], IMAGE_NODE);
        assert_eq!(wf.as_object().unwrap().len(), 16);
        assert!(
            !wf.as_object()
                .unwrap()
                .values()
                .any(|n| n["class_type"] == "RembgByBiRefNet")
        );
    }

    #[test]
    fn every_link_points_to_an_existing_node() {
        let wf = workflow();
        let nodes = wf.as_object().unwrap();
        for (id, node) in nodes {
            for (name, input) in node["inputs"].as_object().unwrap() {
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
