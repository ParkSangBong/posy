-- 새 미리보기를 만든 IP와 시각(Phase 17, ADR-0011). IP당 최근 24시간 한도를 세는 데만 쓰고,
-- 24시간이 지난 줄은 새 미리보기를 만들 때 지운다. 미리보기(previews)는 오래 남으므로 IP를 거기에 두지 않는다
CREATE TABLE preview_requests (
    ip text NOT NULL,
    created_at timestamptz NOT NULL DEFAULT now()
);

CREATE INDEX preview_requests_ip_created_at ON preview_requests (ip, created_at);
