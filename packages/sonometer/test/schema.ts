// Test help: the JSON Schemas that the build writes.
import { readFileSync } from "node:fs";
import { join } from "node:path";

export type Schema = {
  type?: string | string[];
  anyOf?: Schema[];
  oneOf?: Schema[];
  const?: string;
  items?: Schema;
  enum?: string[];
  $ref?: string;
  properties?: Record<string, Schema>;
  required?: string[];
  $defs?: Record<string, Schema>;
};

export function readSchema(name: string): Schema {
  const file = join(import.meta.dirname, "../types", `${name}.schema.json`);
  return JSON.parse(readFileSync(file, "utf8"));
}

/**
 * Whether a value fits a schema, as far as these schemas go. A field that the
 * schema doesn't have is refused too, though a schema would let it pass.
 */
export function fits(schema: Schema, value: unknown, all = schema.$defs ?? {}): boolean {
  const { $ref, anyOf, oneOf, enum: names, const: name, items, properties, required } = schema;
  if ($ref !== undefined) return fits(all[$ref.replace("#/$defs/", "")] ?? {}, value, all);
  if (anyOf !== undefined) return anyOf.some((one) => fits(one, value, all));
  if (names !== undefined) return names.some((it) => it === value);
  if (name !== undefined) return name === value;
  if (properties !== undefined && oneOf !== undefined) {
    const whole = (one: Schema): Schema => ({
      type: "object",
      properties: { ...properties, ...one.properties },
      required: [...(required ?? []), ...(one.required ?? [])],
    });
    return oneOf.some((one) => fits(whole(one), value, all));
  }
  if (oneOf !== undefined) return oneOf.some((one) => fits(one, value, all));
  const type = Array.isArray(value) ? "array" : value === null ? "null" : typeof value;
  const isType = [schema.type].flat().some((it) => (it === "integer" ? "number" : it) === type);
  if (!isType) return false;
  if (Array.isArray(value)) return value.every((it) => fits(items ?? {}, it, all));
  if (typeof value !== "object" || value === null) return true;
  const fields = new Map(Object.entries(value));
  return (
    (required ?? []).every((it) => fields.has(it)) &&
    [...fields].every(([it, held]) => fits(properties?.[it] ?? {}, held, all))
  );
}
