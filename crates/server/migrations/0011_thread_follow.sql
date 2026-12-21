-- Yanıt dizilerini takip etme (18. gün)

-- Elle seçilmişse o geçerlidir: `notification_overrides` içinde dizinin ilk mesajı için 'all' takip,
-- diğerleri takip değil. Seçilmemişse diziyi başlatan, yanıtlayan ya da orada anılan takip eder.
CREATE FUNCTION thread_followed(root UUID, person UUID) RETURNS BOOLEAN LANGUAGE sql STABLE AS $$
    SELECT COALESCE(
        (SELECT o.level = 'all' FROM notification_overrides o WHERE o.user_id = person AND o.target_id = root),
        EXISTS (SELECT 1 FROM messages m WHERE m.id = root AND m.author_id = person)
        OR EXISTS (SELECT 1 FROM messages m WHERE m.thread_root = root AND m.deleted_at IS NULL
                   AND (m.author_id = person OR person = ANY(m.mentions)))
    )
$$;
