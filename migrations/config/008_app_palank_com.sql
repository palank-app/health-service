-- The CRM answers on app.palank.com. app.palank.fr redirects there.
--
--   wrangler d1 execute status-config --remote --file migrations/config/008_app_palank_com.sql

update targets
   set url = 'https://app.palank.com/api/v1/health'
 where slug = 'app';
