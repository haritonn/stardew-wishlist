CREATE TRIGGER limit_users_to_two
BEFORE INSERT ON users
WHEN (SELECT COUNT(*) FROM users) >= 2
BEGIN
    SELECT RAISE(ABORT, 'account limit reached: maximum 2 users');
END;
