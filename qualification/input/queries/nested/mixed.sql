UPDATE accounts SET status = 'closed' -- WHERE id = 1
;
MERGE INTO t USING s ON (t.id = s.id)
WHEN MATCHED THEN UPDATE SET t.v = s.v;
