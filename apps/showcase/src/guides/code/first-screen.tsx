"use client";

import { Button, Input, toast } from "@logicplanes/kaeso-ui";

export function FirstScreen() {
  return (
    <div className="mx-auto flex max-w-400 flex-col gap-16 p-24">
      <Input label="Name" placeholder="checkout-web" />
      <Button variant="primary" onClick={() => toast.success("Key created")}>
        Create key
      </Button>
    </div>
  );
}
