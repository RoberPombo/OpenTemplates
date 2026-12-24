/**
 * Estrechado de payloads del servidor opencode en la frontera.
 *
 * El puerto deja los datos en `unknown` a propósito; estas funciones son el
 * único lugar que conoce la forma del servidor y la convierten a los tipos
 * estructurales del dominio. Ante un payload inválido devuelven una entrada
 * vacía en vez de romper la UI.
 *
 * Implementación dividida por áreas en `./opencodePayloads/`; este fichero
 * mantiene las mismas exportaciones públicas para los adaptadores.
 */
export { toSessionContextRaw, toSessionContextUsage } from "../domain/chat/context";
export * from "./opencodePayloads/modelsUsage";
export * from "./opencodePayloads/messagesAssets";
export * from "./opencodePayloads/permissionsForms";
export * from "./opencodePayloads/commands";
export * from "./opencodePayloads/filesTerminal";
export * from "./opencodePayloads/eventsLogs";
