import { useMutation } from "@tanstack/react-query";
import type { Server } from "@/lib/api";
import { client, refreshState } from "@/lib/server";
import { t } from "@/lib/text";
import { call, type Failure } from "@/lib/transport";
import { Button, Dialog, FailureNotice } from "@/ui";

const text = t.forget;

export function ForgetDialog({
  server,
  title,
  open,
  onClose,
}: {
  server: Server;
  title: string;
  open: boolean;
  onClose: () => void;
}) {
  const forget = useMutation<null, Failure, boolean>({
    mutationFn: (uninstall) => call<null>("server_forget", { server: server.id, uninstall }),
    onSuccess: async () => {
      onClose();
      await refreshState();
      client.removeQueries({ queryKey: [server.id] });
    },
  });
  return (
    <Dialog
      open={open}
      onClose={() => {
        if (forget.isPending) return;
        forget.reset();
        onClose();
      }}
      title={title}
      footer={
        <>
          <Button onClick={onClose} disabled={forget.isPending} autoFocus>
            {t.common.cancel}
          </Button>
          {forget.isError && (
            <Button onClick={() => forget.mutate(false)} busy={forget.isPending}>
              {text.onlyHere}
            </Button>
          )}
          <Button variant="danger" onClick={() => forget.mutate(true)} busy={forget.isPending}>
            {text.confirm}
          </Button>
        </>
      }
    >
      <p>{text.body}</p>
      {forget.error && (
        <>
          <FailureNotice failure={forget.error} />
          <p>{text.onlyHereBody}</p>
        </>
      )}
    </Dialog>
  );
}
