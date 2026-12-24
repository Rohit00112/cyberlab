# Website

The Next.js website of IIC CyberLab. It shows data and sends actions; every rule is decided by the API.

| Folder | Holds |
| --- | --- |
| `app/` | Routes. A page picks a feature and a title, nothing more. `app/auth/` holds the sign-in handlers |
| `features/` | Screens and their parts, one folder for each area |
| `components/ui/`, `components/shell/` | The design system and the page frame ([design](../wiki/design.md)) |
| `lib/` | API client, session, permissions, formats |
| `lib/api/schema.d.ts` | Generated from the API: `../tests/check-generated.sh --write` |
| `tests/unit/`, `tests/e2e/`, `tests/stack/` | Tests ([testing](../wiki/testing.md)) |

The access token stays in memory. The refresh token is in a cookie that scripts cannot read. `proxy.ts` sets the content security policy.

```bash
pnpm install && pnpm dev
```

The settings are in [`web/Dockerfile`](Dockerfile). `NEXT_PUBLIC_` values are part of the built files, so a change needs a new build.
