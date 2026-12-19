import type { Meta, StoryObj } from "@storybook/react-vite";
import { useState } from "react";
import appIcon from "@/assets/brand/aresdive-app-icon.svg";
import idleIcon from "@/assets/brand/state-idle.svg";
import listeningIcon from "@/assets/brand/state-listening.svg";
import workingIcon from "@/assets/brand/state-working.svg";
import pausedIcon from "@/assets/brand/state-paused.svg";
import { Command, CommandEmpty, CommandInput, CommandItem, CommandList } from "@/components/ui/command";

function CommandSurface() {
  const [value, setValue] = useState("");
  return (
    <section className="command-card" aria-label="Vista previa de la barra de comandos">
      <div className="command-brand-row">
        <img className="command-brand" src={appIcon} alt="" />
        <div className="command-title"><strong>¿Qué quieres hacer?</strong><span>AresDive · simulación local</span></div>
        <kbd>Ctrl</kbd><kbd>Shift</kbd><kbd>Espacio</kbd>
      </div>
      <Command shouldFilter={false}>
        <CommandInput placeholder="Escribe una tarea…" value={value} onValueChange={setValue} aria-label="Describe una tarea" />
        <CommandList>
          <div className="command-list-heading">Tareas recientes</div>
          <CommandItem value="bloc" onSelect={() => setValue("Abre el bloc de notas")}>Abre el bloc de notas</CommandItem>
          <CommandItem value="captura" onSelect={() => setValue("Captura la ventana activa")}>Captura la ventana activa</CommandItem>
          <CommandEmpty>Escribe una tarea para continuar.</CommandEmpty>
        </CommandList>
      </Command>
      <div className="command-footer"><span>Solo simulación · no se controlan aplicaciones</span><button className="command-submit" disabled={!value.trim()}>Empezar<kbd>↵</kbd></button></div>
    </section>
  );
}

const meta = { title: "AresDive/Command bar", component: CommandSurface, parameters: { layout: "fullscreen" } } satisfies Meta<typeof CommandSurface>;
export default meta;
type Story = StoryObj<typeof meta>;

export const Default: Story = {};

function AgentStateGallery() {
  const states = [
    ["En reposo", idleIcon],
    ["Escuchando", listeningIcon],
    ["Trabajando", workingIcon],
    ["En pausa", pausedIcon],
  ];
  return (
    <section className="panel state-gallery" aria-label="Iconos de estado de AresDive">
      {states.map(([label, icon]) => (
        <div className="state-sample" key={label}>
          <span className="agent-mark" style={{ maskImage: `url(${icon})` }} aria-hidden="true" />
          <span>{label}</span>
        </div>
      ))}
    </section>
  );
}

export const AgentStates: Story = { render: () => <AgentStateGallery /> };
