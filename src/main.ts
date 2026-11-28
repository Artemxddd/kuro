import { mount } from "svelte";
import "@fontsource-variable/manrope";
import "@fontsource-variable/onest";
import "@fontsource-variable/inter";
import "@fontsource-variable/unbounded";
import "@fontsource-variable/comfortaa";
import "@fontsource-variable/jetbrains-mono";
import "./app.css";
import App from "./App.svelte";

const app = mount(App, { target: document.getElementById("app")! });

export default app;
