// Server time for shopping lists made without AI: recipes and named products.
// docker run --rm --network host -v "$PWD:/repo:ro" -w /repo grafana/k6 run bench/assistant.js
import http from "k6/http";
import { check } from "k6";

const API = __ENV.API_URL || "http://localhost:8000";
const QUESTIONS = [
  "What do I need for a vegetable curry?",
  "pancakes",
  "milk, eggs and bananas",
  "I want to make spaghetti bolognese",
  "bread and butter",
];

export const options = {
  vus: 4,
  duration: __ENV.SHORT === "1" ? "10s" : "30s",
  summaryTrendStats: ["count", "p(50)", "p(95)", "p(99)", "max"],
  thresholds: { http_req_duration: ["p(95)<100"], checks: ["rate==1"] },
};

export default function () {
  const question = QUESTIONS[(__ITER + __VU) % QUESTIONS.length];
  const reply = http.post(`${API}/v1/assistant`, JSON.stringify({ question }), {
    headers: { "content-type": "application/json", "x-visitor-address": `192.0.2.${__VU}` },
  });
  check(reply, {
    "status is 200": (r) => r.status === 200,
    "answered from recipes, not AI": (r) => r.body.includes('"source": "recipe"') || r.body.includes('"source":"recipe"') || r.body.includes('"source": "products"') || r.body.includes('"source":"products"'),
  });
}
