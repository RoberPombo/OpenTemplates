import ReactDOM from "react-dom/client";
import App from "./App";
import { migrateLegacyPreferences } from "./data/migrateLegacyPreferences";
import { LocalStoragePreferences } from "./data/LocalStoragePreferences";
import { AppProvider } from "./presentation/context/AppContext";
import { applyTheme, readThemeSelection } from "./presentation/theme/themeRuntime";
import { applyTypography, readTypography } from "./presentation/theme/typographyRuntime";
import { disableNativeContextMenu } from "./presentation/nativeContextMenu";

// El menú nativo del webview (Inspect element) no pinta nada en la app; los
// menús contextuales propios se siguen abriendo.
disableNativeContextMenu();

// El tema y la tipografía se resuelven antes de montar React para no pintar con
// los valores anteriores. `index.html` deja `data-theme` listo aún antes.
migrateLegacyPreferences();
applyTheme(readThemeSelection(new LocalStoragePreferences()));
applyTypography(readTypography(new LocalStoragePreferences()));

ReactDOM.createRoot(document.getElementById("root") as HTMLElement).render(
  <AppProvider>
    <App />
  </AppProvider>,
);
