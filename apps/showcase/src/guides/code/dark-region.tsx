import { Button, Menu, PortalContainer } from "@logicplanes/kaeso-ui";

export function DarkPreview() {
  return (
    <div data-theme="dark" className="bg-panel text-fg">
      <PortalContainer>
        <Menu>
          <Menu.Trigger>
            <Button>Actions</Button>
          </Menu.Trigger>
          <Menu.Content>
            <Menu.Item>Rename</Menu.Item>
          </Menu.Content>
        </Menu>
      </PortalContainer>
    </div>
  );
}
