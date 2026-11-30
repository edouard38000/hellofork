// Onboarding, step 1: what HelloFork is, and that it's free (ticket #5).
import { OnboardingStep } from "../../components/OnboardingStep/OnboardingStep";
import { navigate } from "../../lib/router";
import { Icon } from "../../ui/Icon";

export function Welcome() {
  return (
    <OnboardingStep
      stage="Welcome"
      title="Your weekly meal kit, cooked up by your own AI"
      lead="HelloFork plans a menu that fits you, gives you recipe cards and a cook mode, and fills your Instacart cart in one click."
      next={{ label: "Get started", onClick: () => navigate({ screen: "agent" }) }}
      aside={
        <>
          <h2>What's waiting for you</h2>
          <ul className="onb-checks">
            {[
              "A fresh menu every week, written for your tastes",
              "Clear recipe cards with amounts for 2, 3, 4 or 6",
              "Every ingredient in your Instacart cart, ready to check out",
              "Cook from your phone in the kitchen",
            ].map((t) => (
              <li key={t}>
                <Icon name="check" size={24} />
                <span>{t}</span>
              </li>
            ))}
          </ul>
        </>
      }
    >
      <span className="onb-free">
        <Icon name="tag" size={22} /> Free, no subscription
      </span>
      <p className="onb-lead">
        It runs on the AI you already use on this computer: Claude Code, Codex or Gemini CLI. No account to create, no box
        to pay for. You check out on Instacart yourself.
      </p>
      <p className="privacy-note">
        <Icon name="shield" size={20} />
        <span>Everything stays on your computer. HelloFork never asks for your AI or Instacart password.</span>
      </p>
    </OnboardingStep>
  );
}
