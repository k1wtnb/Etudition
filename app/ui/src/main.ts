import { mount } from "svelte";
import App from "./App.svelte";
import "./theme.css";

const target = document.getElementById("app");
if (target === null) {
  throw new Error("#app が見つからない");
}

export default mount(App, { target });
