import { useI18n } from "../../i18n";
import { useWizardStore } from "../../store/wizard";
import { Button } from "../../components/ui";
import { IconChevronLeft, IconChevronRight } from "../../components/icons";
import StepSource from "./StepSource";
import StepLoop from "./StepLoop";
import StepAudio from "./StepAudio";
import StepBuild from "./StepBuild";

const STEP_TITLE_KEYS = ["wizard.step1", "wizard.step2", "wizard.step3", "wizard.step4"];

export default function Create() {
  const { t } = useI18n();

  const step = useWizardStore((s) => s.step);
  const setStep = useWizardStore((s) => s.setStep);
  const sourceKind = useWizardStore((s) => s.sourceKind);
  const videoPath = useWizardStore((s) => s.videoPath);
  const workshopItem = useWizardStore((s) => s.workshopItem);
  const loopStart = useWizardStore((s) => s.loopStart);
  const loopEnd = useWizardStore((s) => s.loopEnd);

  const hasSource =
    sourceKind === "scene" ||
    (sourceKind === "video" && videoPath != null) ||
    (sourceKind === "workshop" && workshopItem != null);

  const canProceed =
    step === 1
      ? hasSource
      : step === 2
        ? sourceKind === "scene" || loopEnd > loopStart
        : true;

  return (
    <div className="flex h-full flex-col">
      {/* Step indicator */}
      <div className="flex items-center justify-center gap-1 border-b border-neutral-800 px-8 py-4">
        {STEP_TITLE_KEYS.map((key, i) => {
          const n = i + 1;
          const active = n === step;
          const done = n < step;
          return (
            <div key={key} className="flex items-center">
              {i > 0 && <div className="mx-2 h-px w-8 bg-neutral-800" />}
              <div className="flex items-center gap-2">
                <span
                  className={`flex h-6 w-6 items-center justify-center rounded-full text-xs font-semibold ${
                    active
                      ? "bg-dota-red text-white"
                      : done
                        ? "bg-dota-accent/30 text-dota-accent"
                        : "bg-neutral-800 text-neutral-500"
                  }`}
                >
                  {n}
                </span>
                <span
                  className={`text-sm ${
                    active ? "font-medium text-neutral-100" : "text-neutral-500"
                  }`}
                >
                  {t(key)}
                </span>
              </div>
            </div>
          );
        })}
      </div>

      {/* Step content */}
      <div className="flex-1 overflow-y-auto px-8 py-6">
        {step === 1 && <StepSource />}
        {step === 2 && <StepLoop />}
        {step === 3 && <StepAudio />}
        {step === 4 && <StepBuild />}
      </div>

      {/* Footer nav */}
      <div className="flex items-center justify-between border-t border-neutral-800 px-8 py-4">
        <div>
          {step > 1 && (
            <Button onClick={() => setStep(step - 1)}>
              <IconChevronLeft size={16} />
              {t("wizard.back")}
            </Button>
          )}
        </div>
        <div className="flex items-center gap-3">
          <span className="text-xs text-neutral-500">
            {t("wizard.steps", { current: step, total: 4 })}
          </span>
          {step < 4 && (
            <Button
              variant="primary"
              disabled={!canProceed}
              onClick={() => setStep(step + 1)}
            >
              {t("wizard.next")}
              <IconChevronRight size={16} />
            </Button>
          )}
        </div>
      </div>
    </div>
  );
}
