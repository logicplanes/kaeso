import { describe, expect, it, vi } from "vitest";
import { render, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { Field } from "@logicplanes/taso/field";
import { EffectiveAccess } from "./effective-access.js";
import { RolePicker, type RoleOption } from "./role-picker.js";

const roles: RoleOption[] = [
  {
    value: "owner",
    label: "Owner",
    description: "Everything, including deleting the organization",
    disabled: true,
    disabledReason: "Only owners can make someone an owner",
  },
  { value: "admin", label: "Admin", description: "Everything except ownership and deletion" },
  { value: "developer", label: "Developer", description: "Create projects, see provider keys and usage" },
  { value: "support", label: "Support", description: "Read logs to help customers", custom: true, hint: "6 rights" },
];

describe("RolePicker", () => {
  it("lists built-in roles, then custom ones, and picks one", async () => {
    const onValueChange = vi.fn();
    render(<RolePicker aria-label="Role" roles={roles} value="developer" onValueChange={onValueChange} />);
    expect(screen.getByText("Built-in roles")).toBeInTheDocument();
    expect(screen.getByText("Custom roles")).toBeInTheDocument();
    expect(screen.getByRole("radio", { name: "Developer" })).toBeChecked();
    await userEvent.click(screen.getByText("Support"));
    expect(onValueChange).toHaveBeenCalledWith("support");
  });
  it("keeps a role the person can't give, disabled, with the reason", () => {
    render(<RolePicker aria-label="Role" roles={roles} value="developer" />);
    expect(screen.getByRole("radio", { name: "Owner" })).toHaveAttribute("aria-disabled", "true");
    expect(screen.getByText("Only owners can make someone an owner", { ignore: "script, style, [hidden]" })).toBeVisible();
  });
  it("has no captions without custom roles", () => {
    render(<RolePicker aria-label="Role" roles={roles.filter((r) => !r.custom)} />);
    expect(screen.queryByText("Built-in roles")).not.toBeInTheDocument();
  });
});

describe("RolePicker as a list", () => {
  it("names its groups, and reads a role with its sentence and its hint", () => {
    render(<RolePicker aria-label="Role" roles={roles} defaultValue="support" />);
    const custom = within(screen.getByRole("group", { name: "Custom roles" }));
    expect(custom.getByRole("radio", { name: "Support" })).toHaveAccessibleDescription("6 rights Read logs to help customers");
    expect(within(screen.getByRole("group", { name: "Built-in roles" })).getAllByRole("radio")).toHaveLength(3);
  });
  it("keeps its own choice when nobody controls it", async () => {
    const onValueChange = vi.fn();
    render(<RolePicker roles={roles} onValueChange={onValueChange} />);
    expect(screen.getByRole("radiogroup", { name: "Role" })).toBeInTheDocument();
    await userEvent.click(screen.getByText("Admin"));
    expect(screen.getByRole("radio", { name: "Admin" })).toBeChecked();
    expect(onValueChange).toHaveBeenCalledExactlyOnceWith("admin");
  });
  it("takes the label and the error of its field", () => {
    render(
      <Field label="Role in the project" error="Choose what they may do.">
        <RolePicker roles={roles} />
      </Field>,
    );
    const group = screen.getByRole("radiogroup", { name: "Role in the project" });
    expect(group).toBeInvalid();
    expect(group).toHaveAccessibleDescription("Choose what they may do.");
  });
  it("says why no role can be chosen, and changes nothing", async () => {
    const onValueChange = vi.fn();
    render(<RolePicker aria-label="Role" roles={roles} value="admin" onValueChange={onValueChange} disabled disabledReason="Only their groups give it" />);
    expect(screen.getByRole("radiogroup")).toHaveAccessibleDescription("Only their groups give it");
    await userEvent.click(screen.getByText("Developer"));
    expect(onValueChange).not.toHaveBeenCalled();
  });
  it("shows a role that can only be read", async () => {
    const onValueChange = vi.fn();
    render(<RolePicker aria-label="Role" roles={roles} value="admin" onValueChange={onValueChange} readOnly />);
    await userEvent.click(screen.getByText("Developer"));
    expect(onValueChange).not.toHaveBeenCalled();
    expect(screen.getByRole("radio", { name: "Admin" })).toBeChecked();
  });
});

describe("RolePicker without custom roles", () => {
  it("keeps an answer that is no role apart from the roles, neither with a caption", () => {
    const complaints = vi.spyOn(console, "error").mockImplementation(() => {});
    render(<RolePicker roles={[{ value: "none", label: "Invite only", apart: true }, ...roles.filter((r) => !r.custom)]} value="none" />);
    expect(screen.getAllByRole("radio")[0]).toHaveAccessibleName("Invite only");
    expect(complaints).not.toHaveBeenCalled();
    complaints.mockRestore();
  });
});

describe("RolePicker as a field", () => {
  const field = () => screen.getByRole("combobox", { name: "Role" });
  it("says under it what the chosen role may do, and reads it with the field", async () => {
    render(<RolePicker appearance="select" withDescription roles={roles} defaultValue="admin" />);
    expect(field()).toHaveAccessibleDescription("Everything except ownership and deletion");
    await userEvent.click(field());
    await userEvent.click(await screen.findByRole("option", { name: /Support/ }));
    expect(field()).toHaveTextContent("Support");
    expect(field()).toHaveAccessibleDescription("Read logs to help customers");
  });
  it("says what the role is and why it is off, once each", () => {
    render(<RolePicker appearance="select" label="Role" withDescription roles={roles} value="admin" disabled disabledReason="Ask an owner" />);
    expect(field()).toHaveAttribute("aria-disabled", "true");
    expect(field()).toHaveAccessibleDescription(/^Everything except ownership and deletion\s*Ask an owner$/);
  });
  it("adds a note where the role can only be read", async () => {
    render(<RolePicker appearance="select" withDescription description="Ask an owner" roles={roles} value="admin" readOnly />);
    expect(field()).toHaveAccessibleDescription(/^Everything except ownership and deletion\s*Ask an owner$/);
    await userEvent.click(field());
    expect(screen.queryByRole("option")).not.toBeInTheDocument();
  });
  it("puts an answer that is no role before them, under no caption, and keeps what a role is beside why it can't be given", async () => {
    render(<RolePicker appearance="select" roles={[...roles, { value: "all", label: "Every role", apart: true }]} value="all" />);
    await userEvent.click(field());
    expect((await screen.findAllByRole("option"))[0]).toHaveTextContent("Every role");
    expect(within(screen.getByRole("group", { name: "Built-in roles" })).queryByText("Every role")).not.toBeInTheDocument();
    expect(screen.getByRole("option", { name: /Owner/ })).toHaveTextContent(
      "Everything, including deleting the organizationOnly owners can make someone an owner",
    );
  });
});

describe("EffectiveAccess", () => {
  it("says what is granted per group in words", () => {
    render(
      <EffectiveAccess
        sources={[{ label: "Developer" }]}
        groups={[
          {
            label: "Keys",
            rights: [
              { code: "keys.view", label: "View keys", description: "", granted: true },
              { code: "keys.manage", label: "Manage keys", description: "", granted: false },
            ],
          },
          { label: "Logs", rights: [{ code: "logs.view", description: "", granted: true }] },
          { label: "Members", rights: [{ code: "members.view", description: "", granted: false }] },
        ]}
      />,
    );
    expect(screen.getByText("View keys")).toBeInTheDocument();
    expect(screen.getByText("1 of 2")).toBeInTheDocument();
    expect(screen.getByText("Every right")).toBeInTheDocument();
    expect(screen.getByText("No rights")).toBeInTheDocument();
    expect(screen.getByText("Members")).toBeInTheDocument();
    expect(screen.getByText("Developer")).toBeInTheDocument();
  });
  it("centres a group on one line in its 40px row, stacked or in columns", () => {
    render(<EffectiveAccess groups={[{ label: "Keys", rights: [{ code: "keys.view", label: "View keys", description: "", granted: true }] }]} />);
    expect(screen.getByText("Keys").parentElement).toHaveClass("min-h-40", "justify-center", "@auth:content-center");
  });
});

describe("RolePicker figures", () => {
  it("sets a count in tabular figures and a hint with a hyphenated word as written", () => {
    render(<RolePicker aria-label="Role" roles={[...roles, { value: "ops", label: "Ops", custom: true, hint: "Read-only" }]} />);
    expect(screen.getByText("6 rights")).toHaveClass("tabular");
    expect(screen.getByText("Read-only")).not.toHaveClass("tabular");
  });
});
