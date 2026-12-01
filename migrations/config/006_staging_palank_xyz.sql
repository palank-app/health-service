-- Staging answers on palank.xyz.
--
--   wrangler d1 execute status-config --remote --file migrations/config/006_staging_palank_xyz.sql

update targets set url = 'https://app.palank.xyz/api/v1/health' where slug = 'app-staging';
