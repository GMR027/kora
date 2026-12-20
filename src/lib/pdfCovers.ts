import * as pdfjsLib from "pdfjs-dist";
import workerUrl from "pdfjs-dist/build/pdf.worker.min.mjs?url";
import { readerPdfBytes } from "./api";

pdfjsLib.GlobalWorkerOptions.workerSrc = workerUrl;

const PAGES = 4;
const WIDTH = 900;

/// Dibuja las primeras páginas del PDF con pdf.js. Es la ruta que usa Android,
/// donde el backend no incluye PDFium y no puede rasterizar páginas.
export async function renderPdfCovers(bookId: string): Promise<string[]> {
  const loading = pdfjsLib.getDocument({
    data: new Uint8Array(await readerPdfBytes(bookId)),
    cMapUrl: "/pdfjs/cmaps/",
    cMapPacked: true,
    standardFontDataUrl: "/pdfjs/standard_fonts/",
  });
  try {
    const document_ = await loading.promise;
    const covers: string[] = [];
    for (let index = 1; index <= Math.min(PAGES, document_.numPages); index += 1) {
      const page = await document_.getPage(index);
      const base = page.getViewport({ scale: 1 });
      const viewport = page.getViewport({ scale: WIDTH / base.width });
      const canvas = document.createElement("canvas");
      canvas.width = Math.round(viewport.width);
      canvas.height = Math.round(viewport.height);
      await page.render({ canvas, viewport }).promise;
      covers.push(canvas.toDataURL("image/jpeg", 0.9));
      page.cleanup();
    }
    return covers;
  } finally {
    await loading.destroy();
  }
}
