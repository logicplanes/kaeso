-- The formats a custom provider generates in besides `generation`, each with whether it counts
-- tokens there. Every entry has to be one of the five below.
ALTER TABLE custom_providers
    ADD COLUMN more_formats jsonb NOT NULL DEFAULT '[]'
        CONSTRAINT custom_providers_more_formats_check CHECK (
            jsonb_typeof(more_formats) = 'array'
            AND jsonb_array_length(more_formats) <= 2
            AND more_formats <@ '[
                {"format": "openai_chat", "count_tokens": false},
                {"format": "openai_responses", "count_tokens": false},
                {"format": "openai_responses", "count_tokens": true},
                {"format": "anthropic_messages", "count_tokens": false},
                {"format": "anthropic_messages", "count_tokens": true}
            ]'::jsonb
        );
