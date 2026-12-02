// 예산 알림을 받아 결제 연결을 끊는 로직의 테스트. 실행: node --test infra/budget-guard
import { test } from "node:test";
import assert from "node:assert/strict";
import { handleBudgetAlert, billingClient } from "./guard.js";

// Pub/Sub 메시지의 data는 예산 알림 JSON을 base64로 인코딩한 문자열이다
function alert(costAmount, budgetAmount) {
  const json = JSON.stringify({ costAmount, budgetAmount, currencyCode: "KRW" });
  return Buffer.from(json).toString("base64");
}

// 진짜 Cloud Billing API 대신 호출을 기록하는 가짜
function fakeBilling({ enabled = true } = {}) {
  const calls = [];
  return {
    calls,
    isEnabled: async () => enabled,
    disable: async () => {
      calls.push("disable");
    },
  };
}

test("한도 미만이면 결제를 끊지 않는다", async () => {
  const billing = fakeBilling();
  assert.equal(await handleBudgetAlert(alert(4999, 5000), billing), "under");
  assert.deepEqual(billing.calls, []);
});

test("한도와 같으면 결제를 끊는다", async () => {
  const billing = fakeBilling();
  assert.equal(await handleBudgetAlert(alert(5000, 5000), billing), "stopped");
  assert.deepEqual(billing.calls, ["disable"]);
});

test("한도를 넘으면 결제를 끊는다", async () => {
  const billing = fakeBilling();
  assert.equal(await handleBudgetAlert(alert(12000.5, 5000), billing), "stopped");
  assert.deepEqual(billing.calls, ["disable"]);
});

test("이미 끊겨 있으면 다시 끊지 않는다", async () => {
  const billing = fakeBilling({ enabled: false });
  assert.equal(await handleBudgetAlert(alert(6000, 5000), billing), "already_stopped");
  assert.deepEqual(billing.calls, []);
});

test("알림 형식이 이상하면 끊지 않는다", async () => {
  for (const data of [
    "",
    Buffer.from("not json").toString("base64"),
    Buffer.from(JSON.stringify({ costAmount: 6000 })).toString("base64"),
    Buffer.from(JSON.stringify({ costAmount: "6000", budgetAmount: 5000 })).toString("base64"),
  ]) {
    const billing = fakeBilling();
    assert.equal(await handleBudgetAlert(data, billing), "invalid", `data=${data}`);
    assert.deepEqual(billing.calls, []);
  }
});

// fetch 대신 요청을 기록하고 정해진 응답을 돌려주는 가짜
function fakeFetch(responses) {
  const requests = [];
  const fetch = async (url, init = {}) => {
    requests.push({ url, method: init.method ?? "GET", headers: init.headers, body: init.body });
    const body = responses.shift();
    return { ok: true, status: 200, json: async () => body };
  };
  return { fetch, requests };
}

const TOKEN_URL =
  "http://metadata.google.internal/computeMetadata/v1/instance/service-accounts/default/token";
const BILLING_URL = "https://cloudbilling.googleapis.com/v1/projects/posy-prod-516520/billingInfo";

test("isEnabled는 메타데이터 서버 토큰으로 결제 정보를 읽는다", async () => {
  const { fetch, requests } = fakeFetch([{ access_token: "t0k" }, { billingEnabled: true }]);
  const billing = billingClient("posy-prod-516520", fetch);
  assert.equal(await billing.isEnabled(), true);
  assert.equal(requests[0].url, TOKEN_URL);
  assert.equal(requests[0].headers["Metadata-Flavor"], "Google");
  assert.equal(requests[1].url, BILLING_URL);
  assert.equal(requests[1].headers.Authorization, "Bearer t0k");
});

test("disable은 결제 계정 이름을 비워 PUT한다", async () => {
  const { fetch, requests } = fakeFetch([{ access_token: "t0k" }, {}]);
  await billingClient("posy-prod-516520", fetch).disable();
  assert.equal(requests[1].url, BILLING_URL);
  assert.equal(requests[1].method, "PUT");
  assert.deepEqual(JSON.parse(requests[1].body), { billingAccountName: "" });
});

test("API가 실패하면 오류를 던진다", async () => {
  const fetch = async () => ({ ok: false, status: 403, json: async () => ({}) });
  await assert.rejects(billingClient("posy-prod-516520", fetch).isEnabled(), /403/);
});
