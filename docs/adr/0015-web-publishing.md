# 15. Pubblicazione web su Cloudflare Pages

## Stato

Accettata.

## Contesto

La versione per il browser deve essere raggiungibile da subito e da chiunque, all'indirizzo `hirahira.keepcalm.fun`. Il dominio `keepcalm.fun` è dell'autore e ha già il DNS su Cloudflare. Il repository è privato, quindi GitHub Pages richiederebbe un piano a pagamento.

## Decisione

- La versione per il browser si pubblica su **Cloudflare Pages**, nel progetto `hirahira`, con il dominio personalizzato `hirahira.keepcalm.fun`.
- Pubblica il workflow `deploy`, che parte dopo ogni CI verde di un push su `main`. Non ricompila niente: prende il pacchetto `hirahira-web` prodotto e verificato dal job `web` della CI, cioè proprio quello che la CI ha controllato. Se l'unione non tocca niente della versione per il browser, la CI non la ricompila e il workflow non pubblica niente: online resta quella di prima, che è identica.
- Il sito ha due pagine, entrambe in `web/site` e copiate in `web/dist` da `scripts/build-web.sh`:
  - `/` è la presentazione in inglese, indicizzabile, con il manuale e i 24 fiori;
  - `/play` è il gioco, escluso dall'indice con `noindex`.

  Completano il sito `robots.txt`, `sitemap.xml` e i dati strutturati schema.org (`VideoGame`).
- Le credenziali sono due segreti del repository, `CLOUDFLARE_API_TOKEN` (con il solo permesso Cloudflare Pages: Edit) e `CLOUDFLARE_ACCOUNT_ID`. Finché mancano, il workflow avvisa e non pubblica.
- Il resto del dominio non si tocca:
  - `keepcalm.fun` resta libero per altri giochi o per una pagina di presentazione;
  - `www` resta il vecchio sito;
  - la posta resta su register.it.

- **Versione della build.** `hirahira.js` e `hirahira_bg.wasm` vanno sempre in coppia, perché i nomi che il JS chiama nel wasm cambiano a ogni build. `scripts/build-web.sh` li mette in `/v/<impronta>/`, dove l'impronta sono i primi 12 caratteri dello SHA-256 dei due file, e scrive quell'indirizzo nella pagina del gioco, `play.html`.
- **Cache.** `web/_headers` lascia in cache per un anno i file in `/v/` e chiede di ricontrollare solo la pagina. Prima un browser poteva tenere per 4 ore il JS vecchio, unirlo al wasm nuovo e fermarsi con un `TypeError`.

## Conseguenze

- Ogni unione in `main` arriva online in pochi minuti, anche se è a metà di un lavoro: `main` deve restare sempre giocabile.
- Il gioco è pubblico fin da ora.
- Cambiare hosting vuol dire cambiare solo il passo di pubblicazione: il pacchetto resta lo stesso.
