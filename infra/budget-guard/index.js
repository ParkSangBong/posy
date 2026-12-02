// Cloud Run Functions 진입점. 로직은 guard.js에 있다(테스트는 guard.test.js).
// 배포 방법은 README.md
import functions from "@google-cloud/functions-framework";
import { billingClient, handleBudgetAlert } from "./guard.js";

functions.cloudEvent("budgetGuard", async (event) => {
  const billing = billingClient(process.env.PROJECT_ID);
  const result = await handleBudgetAlert(event.data?.message?.data ?? "", billing);
  console.log("budget-guard:", result);
});
