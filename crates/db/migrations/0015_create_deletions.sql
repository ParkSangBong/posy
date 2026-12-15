-- 운영자가 지운 미리보기의 기록(Phase 26). 이용자가 삭제를 요청하면 미리보기와 사진을 지우고 여기에 한 줄 남긴다.
-- 지웠다는 증거로 서비스를 운영하는 동안 계속 둔다. 개인정보(IP, 연락처)는 넣지 않는다.
-- 미리보기는 지워지고 없으므로 previews를 참조(외래 키)하지 않는다
CREATE TABLE deletions (
    preview_id text NOT NULL,
    -- 왜 지웠는지 짧게 (예: "이용자 요청"). 빈 이유는 받지 않는다
    reason text NOT NULL CHECK (btrim(reason, E' \t\r\n') <> ''),
    deleted_at timestamptz NOT NULL DEFAULT now()
);
