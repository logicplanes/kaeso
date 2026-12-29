export const DECISION_DIALECTS: readonly string[] = ["openai_decisions", "system_one", "gemini_decisions"];
export const isDecisionDialect = (dialect: string | null | undefined): boolean => !!dialect && DECISION_DIALECTS.includes(dialect);
