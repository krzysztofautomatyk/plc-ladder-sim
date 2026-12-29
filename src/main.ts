import { logWindowErrors } from "./shared/lib/windowErrors";
import { mount } from "svelte";
import App from "./app/App.svelte";
import "./app/styles/app.css";

// Before the window is built, so that an error in building it is in the log too.
logWindowErrors();

const app = mount(App, {
  target: document.getElementById("app")!,
});

export default app;
