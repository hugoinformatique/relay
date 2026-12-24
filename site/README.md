# Page de présentation / Landing page

Page statique en Astro, en français. / Static Astro page, in French.

```sh
npm ci
npm run dev      # développement / development
npm run check    # types
npm test         # la nuit de la démonstration / the night of the demonstration
npm run build    # sortie dans dist/ / output in dist/
```

- Réglages avant mise en ligne / Settings before going live : `src/site.config.ts`
- Direction et vérifications / Direction and checks : [DESIGN-BRIEF.md](DESIGN-BRIEF.md)
- Références / References : [DESIGN-REFERENCES.md](DESIGN-REFERENCES.md)
- Images et droits / Images and rights : [ASSET-SOURCES.md](ASSET-SOURCES.md)

Refaire les captures de l'app / Retake the app screenshots, depuis / from `apps/desktop` :

```sh
SITE_SHOTS=/tmp/captures SITE_FONTS="$PWD/../../site/node_modules" npx playwright test site
cd ../../site && node scripts/images.mjs /tmp/captures
```
