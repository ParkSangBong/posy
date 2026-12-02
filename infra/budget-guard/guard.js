// 예산 알림(Pub/Sub)을 받아 지출이 예산에 닿으면 프로젝트의 결제 연결을 끊는다.
// Google Cloud에는 지출 상한이 없어서, 공식 문서가 안내하는 방식대로 직접 끊는다.
// 결제가 끊기면 Cloud Run 등 유료 서비스가 멈춘다(DB는 Neon에 있어 영향 없음).

const TOKEN_URL =
  "http://metadata.google.internal/computeMetadata/v1/instance/service-accounts/default/token";

// data: Pub/Sub 메시지의 data(예산 알림 JSON의 base64).
// 돌려주는 값: "under" | "stopped" | "already_stopped" | "invalid" (로그에서 바로 읽힌다)
export async function handleBudgetAlert(data, billing) {
  const alert = parseAlert(data);
  if (!alert) {
    // 던지지 않는다: 재시도가 켜져 있으면 같은 메시지가 계속 다시 들어온다
    console.error("예산 알림 형식이 이상하다:", data);
    return "invalid";
  }
  if (alert.costAmount < alert.budgetAmount) return "under";
  if (!(await billing.isEnabled())) return "already_stopped";
  await billing.disable();
  return "stopped";
}

function parseAlert(data) {
  try {
    const alert = JSON.parse(Buffer.from(data, "base64").toString("utf8"));
    const { costAmount, budgetAmount } = alert;
    if (typeof costAmount !== "number" || typeof budgetAmount !== "number") return null;
    return { costAmount, budgetAmount };
  } catch {
    return null;
  }
}

// Cloud Billing API 클라이언트. 토큰은 함수의 서비스 계정 것을 메타데이터 서버에서 받는다.
export function billingClient(projectId, fetch = globalThis.fetch) {
  const url = `https://cloudbilling.googleapis.com/v1/projects/${projectId}/billingInfo`;

  async function call(url, init) {
    const res = await fetch(url, init);
    if (!res.ok) throw new Error(`${init.method ?? "GET"} ${url} 실패: ${res.status}`);
    return res.json();
  }

  async function authHeaders() {
    const { access_token } = await call(TOKEN_URL, { headers: { "Metadata-Flavor": "Google" } });
    return { Authorization: `Bearer ${access_token}`, "Content-Type": "application/json" };
  }

  return {
    isEnabled: async () => {
      const info = await call(url, { headers: await authHeaders() });
      return info.billingEnabled === true;
    },
    disable: async () => {
      await call(url, {
        method: "PUT",
        headers: await authHeaders(),
        body: JSON.stringify({ billingAccountName: "" }),
      });
    },
  };
}
