import React from "react";
import ReactDOM from "react-dom/client";
import App from "./App";
import "./styles.css";

// Os botões laterais do mouse não podem navegar "voltar/avançar" dentro do editor.
for (const type of ["mouseup", "mousedown", "auxclick"] as const) {
  window.addEventListener(type, (e) => (e.button === 3 || e.button === 4) && e.preventDefault(), true);
}
// Menu de contexto do navegador só em campos de texto.
window.addEventListener("contextmenu", (e) => {
  const t = e.target as HTMLElement;
  if (!(t instanceof HTMLInputElement || t instanceof HTMLTextAreaElement)) e.preventDefault();
});

ReactDOM.createRoot(document.getElementById("root") as HTMLElement).render(
  <React.StrictMode>
    <App />
  </React.StrictMode>,
);
