-- The website answers on www.palank.com. www.palank.fr redirects there.
--
--   wrangler d1 execute status-config --remote --file migrations/config/007_palank_com.sql

update targets
   set name = 'Site vitrine (www.palank.com)',
       url  = 'https://www.palank.com/api/v1/health'
 where slug = 'website';
