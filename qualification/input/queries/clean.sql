-- Daily report.
SELECT o.id, o.total
FROM orders o
WHERE o.created_at >= date'2026-01-01'
ORDER BY o.id;
