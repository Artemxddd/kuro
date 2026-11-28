import { mount } from "svelte";
import "./app.css";
import MobileApp from "./MobileApp.svelte";

const app = mount(MobileApp, { target: document.getElementById("app")! });

export default app;
