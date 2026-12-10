import { basePath } from "../../lib/base-path";
import {
  notfoundRoot,
  notfoundContent,
  notfoundTitle,
  notfoundMessage,
  notfoundHomeBtn,
} from "./404-page.css";

export function NotFound() {
  return (
    <div class={notfoundRoot}>
      <section class={notfoundContent} aria-labelledby="notfound-title">
        <h1 id="notfound-title" class={notfoundTitle}>
          Page not found
        </h1>
        <p class={notfoundMessage}>Nothing lives at this address.</p>
        <a href={`${basePath}/`} class={notfoundHomeBtn}>
          Back to the inbox
        </a>
      </section>
    </div>
  );
}
