//! 사진 한 장을 만드는 ComfyUI 워크플로. 정면은 FLUX 3이 글과 자리 표만으로 그리고,
//! 각도는 Qwen-Image-Edit-2511이 정면 사진을 다른 쪽에서 다시 그린다(ADR-0025).

use comfy::{flux3, qwen};
use serde_json::{Map, Value};

/// 정면 사진 버전(모델·설정·글). 사진과 함께 저장한다. 모델이나 설정, 글의 틀, 자리 표의 규칙을 바꾸면 올린다
pub const WORKFLOW_VERSION: &str = "flux3-image-klein-fp8/photo-6";

/// 각도 사진(정면 사진을 다른 각도로 다시 그리기) 버전
pub const ANGLE_WORKFLOW_VERSION: &str = "qwen-image-edit-2511-q4km-lightning4/angle-5";

/// 모양 고르는 화면의 작은 사진 버전. 글은 정면 사진과 같다
pub const DRAFT_WORKFLOW_VERSION: &str = "flux3-image-klein-fp8/draft-1";

/// 사진을 저장하는 노드 번호. `wait_for_output`에 넘긴다
pub const SAVE_NODE: &str = "16";

/// `prompt`(글과 자리 표)대로 정면 사진을 그려 저장하는 워크플로
pub fn front_workflow(prompt: &str, seed: u64) -> Value {
    let nodes = flux3::photo_nodes(prompt, seed, flux3::FULL);
    saving(nodes, flux3::IMAGE_NODE)
}

/// 같은 사진을 작고 빠르게 그려 저장하는 워크플로
pub fn draft_workflow(prompt: &str, seed: u64) -> Value {
    let nodes = flux3::photo_nodes(prompt, seed, flux3::DRAFT);
    saving(nodes, flux3::IMAGE_NODE)
}

/// 업로드한 정면 사진 `front`를 `prompt`대로 다른 각도에서 다시 그려 저장하는 워크플로
pub fn angle_workflow(front: &str, prompt: &str, seed: u64) -> Value {
    saving(qwen::edit_nodes(front, prompt, seed), qwen::IMAGE_NODE)
}

// 완성된 이미지(노드 `image`)를 그대로 저장하는 노드를 붙인다
fn saving(mut nodes: Map<String, Value>, image: &str) -> Value {
    nodes.insert(
        SAVE_NODE.to_string(),
        serde_json::json!({
            "class_type": "SaveImage",
            "inputs": { "images": [image, 0], "filename_prefix": "posy_photo" }
        }),
    );
    Value::Object(nodes)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn front() -> Value {
        front_workflow("Exactly ten red roses", 1234)
    }

    fn angle() -> Value {
        angle_workflow("front-Ab3dE6gH9k.jpg", "from the left", 1234)
    }

    // class_type이 같은 첫 노드
    fn find<'a>(wf: &'a Value, class: &str) -> Option<&'a Value> {
        let mut nodes = wf.as_object().unwrap().values();
        nodes.find(|n| n["class_type"] == class)
    }

    #[test]
    fn the_front_is_drawn_from_text_alone() {
        let wf = front();
        assert_eq!(find(&wf, "KSampler").unwrap()["inputs"]["seed"], 1234);
        let text = &find(&wf, "CLIPTextEncode").unwrap()["inputs"]["text"];
        assert_eq!(text, "Exactly ten red roses");
        assert_eq!(find(&wf, "LoadImage"), None);
    }

    #[test]
    fn an_angle_edits_the_uploaded_front_photo() {
        let wf = angle();
        let image = &find(&wf, "LoadImage").unwrap()["inputs"]["image"];
        assert_eq!(image, "front-Ab3dE6gH9k.jpg");
        assert_eq!(find(&wf, "KSampler").unwrap()["inputs"]["seed"], 1234);
        let text = &find(&wf, "TextEncodeQwenImageEditPlus").unwrap()["inputs"]["prompt"];
        assert!(text == "from the left" || text == "", "{text}");
    }

    #[test]
    fn both_save_the_finished_image_as_it_is() {
        // 사진은 배경까지 있는 그대로 저장한다 (재료와 달리 배경 제거 노드가 없다)
        for (wf, image) in [(front(), flux3::IMAGE_NODE), (angle(), qwen::IMAGE_NODE)] {
            let save = &wf[SAVE_NODE];
            assert_eq!(save["class_type"], "SaveImage");
            assert_eq!(save["inputs"]["images"][0], image);
            assert_eq!(find(&wf, "RembgByBiRefNet"), None);
        }
    }

    #[test]
    fn every_link_points_to_an_existing_node() {
        for wf in [front(), angle()] {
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
}
