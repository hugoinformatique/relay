import { useState } from "react";
import { Section } from "@/app/Page";
import { t } from "@/lib/text";
import { Button } from "@/ui";
import css from "@/features/settings/settings.module.css";
import { useVoice } from "./dictation";
import { languageName } from "./languages";
import { VoiceDialog } from "./VoiceDialog";

const text = t.voice;

/** Un agent plus ancien ne sait pas transcrire : la section n'apparaît pas. */
export function VoiceSetting({ server }: { server: string }) {
  const status = useVoice(server);
  const [open, setOpen] = useState(false);
  if (!status) return null;
  const voice = status.voice ?? null;
  return (
    <Section title={text.title}>
      <div className={css.line}>
        <p className={voice ? undefined : css.quiet}>
          {voice
            ? text.summary(
                text.services[voice.service],
                voice.language ? languageName(voice.language) : undefined,
              )
            : text.none}
        </p>
        <Button onClick={() => setOpen(true)}>{voice ? text.change : text.choose}</Button>
      </div>
      <VoiceDialog server={server} voice={voice} open={open} onClose={() => setOpen(false)} />
    </Section>
  );
}
