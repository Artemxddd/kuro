import { mount } from "svelte";
import "@fontsource-variable/manrope";
import "@fontsource-variable/onest";
import "@fontsource-variable/inter";
import "@fontsource-variable/unbounded";
import "@fontsource-variable/comfortaa";
import "@fontsource-variable/jetbrains-mono";
import Widget from "./Widget.svelte";

const widget = mount(Widget, { target: document.getElementById("widget")! });

export default widget;
