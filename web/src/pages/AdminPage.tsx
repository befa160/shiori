import { useTranslation } from 'react-i18next'
import { Link } from 'react-router'
import { AdminLibraries } from '@/admin/Libraries'
import { AdminMetadata } from '@/admin/Metadata'
import { PageTurnSetting } from '@/admin/PageTurnSetting'
import { AdminStorage } from '@/admin/Storage'
import { CurrentScan } from '@/admin/Scans'
import { Button } from '@/components/ui/button'
import { ThemeSetting } from '@/admin/ThemeSetting'
import { LanguageSelect } from './LanguageSelect'

/** Administration : passe en cours, comptes, bibliothèques, défauts des comptes (langue, thème,
 * sens des pages) ; l'historique des scans et les comptes ont leur page. */
export function AdminPage() {
  const { t } = useTranslation()
  return (
    <section className="space-y-8">
      <title>{`${t('admin.title')} · Shiori`}</title>
      <h1 className="text-2xl font-semibold">{t('admin.title')}</h1>
      <section aria-labelledby="admin-scan" className="space-y-3">
        <div className="flex flex-wrap items-center justify-between gap-3">
          <h2 id="admin-scan" className="text-lg font-semibold">
            {t('scans.current')}
          </h2>
          <Button asChild variant="secondary">
            <Link to="/admin/scans">{t('scans.historyLink')}</Link>
          </Button>
        </div>
        <CurrentScan />
      </section>
      {/* Deux colonnes sur grand écran, chacune large d'un texte (65ch) comme les cartes. */}
      <div className="max-w-[calc(130ch+2rem)] *:mb-8 *:break-inside-avoid xl:columns-2 xl:gap-8">
        <section aria-labelledby="admin-accounts" className="max-w-prose space-y-3 rounded-md bg-card p-4">
          <h2 id="admin-accounts" className="text-lg font-semibold">
            {t('accounts.title')}
          </h2>
          <p className="text-sm text-muted-foreground">{t('accounts.adminHelpLink')}</p>
          <Button asChild variant="secondary">
            <Link to="/admin/users">{t('accounts.manage')}</Link>
          </Button>
        </section>
        <AdminLibraries />
        <section aria-labelledby="admin-health" className="max-w-prose space-y-3 rounded-md bg-card p-4">
          <h2 id="admin-health" className="text-lg font-semibold">
            {t('health.title')}
          </h2>
          <p className="text-sm text-muted-foreground">{t('health.adminHelp')}</p>
          <Button asChild variant="secondary">
            <Link to="/admin/health">{t('health.link')}</Link>
          </Button>
        </section>
        <section aria-labelledby="admin-offline" className="max-w-prose space-y-3 rounded-md bg-card p-4">
          <h2 id="admin-offline" className="text-lg font-semibold">
            {t('offline.title')}
          </h2>
          <p className="text-sm text-muted-foreground">{t('offline.adminHelp')}</p>
          <Button asChild variant="secondary">
            <Link to="/downloads">{t('offline.manage')}</Link>
          </Button>
        </section>
        <section aria-labelledby="admin-reading" className="max-w-prose space-y-3 rounded-md bg-card p-4">
          <h2 id="admin-reading" className="text-lg font-semibold">
            {t('admin.reading')}
          </h2>
          <PageTurnSetting scope="instance" />
        </section>
        <AdminMetadata />
        <section aria-labelledby="admin-language" className="max-w-prose space-y-3 rounded-md bg-card p-4">
          <h2 id="admin-language" className="text-lg font-semibold">
            {t('admin.language')}
          </h2>
          <p className="text-sm text-muted-foreground">{t('admin.languageHelp')}</p>
          <LanguageSelect scope="instance" label={t('admin.language')} />
        </section>
        <section aria-labelledby="admin-theme" className="max-w-prose space-y-3 rounded-md bg-card p-4">
          <h2 id="admin-theme" className="text-lg font-semibold">
            {t('admin.theme')}
          </h2>
          <ThemeSetting scope="instance" />
        </section>
        <AdminStorage />
      </div>
    </section>
  )
}
