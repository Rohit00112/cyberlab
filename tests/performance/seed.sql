-- Synthetic load: 300 students, 6,000 submissions.
INSERT INTO users(id,keycloak_sub,email,display_name,roles) SELECT gen_random_uuid(),'bench-'||g,'b'||g||'@x.test','Bench '||g,'["student"]' FROM generate_series(1,300) g ON CONFLICT DO NOTHING;
INSERT INTO submissions(id,challenge_id,user_id,is_correct,earned_points,created_at)
SELECT gen_random_uuid(),c.id,u.id,true,c.points,now()-random()*interval '60 days' FROM users u CROSS JOIN challenges c WHERE u.keycloak_sub LIKE 'bench-%' AND random()<0.35 ON CONFLICT DO NOTHING;
INSERT INTO submissions(id,challenge_id,user_id,is_correct,earned_points,created_at)
SELECT gen_random_uuid(),c.id,u.id,false,0,now()-random()*interval '60 days' FROM users u CROSS JOIN challenges c WHERE u.keycloak_sub LIKE 'bench-%' AND random()<0.3;
ANALYZE;
