use std::{cmp::Ordering, collections::BTreeMap, fs::File, io::Read, path::Path};

use porto_adapters::add::{AddPlan, Manager};
use porto_core::integration::{RecipeColor, RecipePresentation, RecipeSource};
use serde::{
    Deserialize, Deserializer,
    de::{self, MapAccess, Visitor},
};

type Version = [u32; 3];
const MAX_RECIPE_BYTES: u64 = 32 * 1024;
const BUILT_INS: &[&str] = &[
    include_str!("../../../recipes/official/alpinejs-astro/recipe.json"),
    include_str!("../../../recipes/official/anyhow-actix-web/recipe.json"),
    include_str!("../../../recipes/official/anyhow-axum/recipe.json"),
    include_str!("../../../recipes/official/anyhow-poem/recipe.json"),
    include_str!("../../../recipes/official/anyhow-rocket/recipe.json"),
    include_str!("../../../recipes/official/anyhow-warp/recipe.json"),
    include_str!("../../../recipes/official/astro-check-astro/recipe.json"),
    include_str!("../../../recipes/official/astro-icon-astro/recipe.json"),
    include_str!("../../../recipes/official/async-trait-actix-web/recipe.json"),
    include_str!("../../../recipes/official/async-trait-axum/recipe.json"),
    include_str!("../../../recipes/official/async-trait-poem/recipe.json"),
    include_str!("../../../recipes/official/async-trait-rocket/recipe.json"),
    include_str!("../../../recipes/official/async-trait-warp/recipe.json"),
    include_str!("../../../recipes/official/axios-nestjs/recipe.json"),
    include_str!("../../../recipes/official/axios-nextjs-app-router/recipe.json"),
    include_str!("../../../recipes/official/bcryptjs-express/recipe.json"),
    include_str!("../../../recipes/official/body-parser-express/recipe.json"),
    include_str!("../../../recipes/official/bullmq-nestjs/recipe.json"),
    include_str!("../../../recipes/official/cache-manager-nestjs/recipe.json"),
    include_str!("../../../recipes/official/casbin-chi/recipe.json"),
    include_str!("../../../recipes/official/casbin-echo/recipe.json"),
    include_str!("../../../recipes/official/casbin-fiber/recipe.json"),
    include_str!("../../../recipes/official/casbin-gin/recipe.json"),
    include_str!("../../../recipes/official/casbin-gorilla-mux/recipe.json"),
    include_str!("../../../recipes/official/chrono-actix-web/recipe.json"),
    include_str!("../../../recipes/official/chrono-axum/recipe.json"),
    include_str!("../../../recipes/official/chrono-poem/recipe.json"),
    include_str!("../../../recipes/official/chrono-rocket/recipe.json"),
    include_str!("../../../recipes/official/chrono-warp/recipe.json"),
    include_str!("../../../recipes/official/class-transformer-nestjs/recipe.json"),
    include_str!("../../../recipes/official/class-validator-nestjs/recipe.json"),
    include_str!(
        "../../../recipes/official/class-variance-authority-nextjs-app-router/recipe.json"
    ),
    include_str!("../../../recipes/official/cloudflare-astro/recipe.json"),
    include_str!("../../../recipes/official/compress-fastify/recipe.json"),
    include_str!("../../../recipes/official/compression-express/recipe.json"),
    include_str!("../../../recipes/official/config-actix-web/recipe.json"),
    include_str!("../../../recipes/official/config-axum/recipe.json"),
    include_str!("../../../recipes/official/config-nestjs/recipe.json"),
    include_str!("../../../recipes/official/config-poem/recipe.json"),
    include_str!("../../../recipes/official/config-rocket/recipe.json"),
    include_str!("../../../recipes/official/config-warp/recipe.json"),
    include_str!("../../../recipes/official/cookie-fastify/recipe.json"),
    include_str!("../../../recipes/official/cookie-parser-express/recipe.json"),
    include_str!("../../../recipes/official/cors-chi/recipe.json"),
    include_str!("../../../recipes/official/cors-echo/recipe.json"),
    include_str!("../../../recipes/official/cors-express/recipe.json"),
    include_str!("../../../recipes/official/cors-fastify/recipe.json"),
    include_str!("../../../recipes/official/cors-fiber/recipe.json"),
    include_str!("../../../recipes/official/cors-gin/recipe.json"),
    include_str!("../../../recipes/official/cors-gorilla-mux/recipe.json"),
    include_str!("../../../recipes/official/dashild-better-auth-nextjs-app-router/recipe.json"),
    include_str!("../../../recipes/official/dashild-nextjs-app-router/recipe.json"),
    include_str!("../../../recipes/official/date-fns-nextjs-app-router/recipe.json"),
    include_str!("../../../recipes/official/dayjs-nextjs-app-router/recipe.json"),
    include_str!("../../../recipes/official/diesel-actix-web/recipe.json"),
    include_str!("../../../recipes/official/diesel-axum/recipe.json"),
    include_str!("../../../recipes/official/diesel-poem/recipe.json"),
    include_str!("../../../recipes/official/diesel-rocket/recipe.json"),
    include_str!("../../../recipes/official/diesel-warp/recipe.json"),
    include_str!("../../../recipes/official/dotenv-express/recipe.json"),
    include_str!("../../../recipes/official/dotenvy-actix-web/recipe.json"),
    include_str!("../../../recipes/official/dotenvy-axum/recipe.json"),
    include_str!("../../../recipes/official/dotenvy-poem/recipe.json"),
    include_str!("../../../recipes/official/dotenvy-rocket/recipe.json"),
    include_str!("../../../recipes/official/dotenvy-warp/recipe.json"),
    include_str!("../../../recipes/official/etag-fastify/recipe.json"),
    include_str!("../../../recipes/official/event-emitter-nestjs/recipe.json"),
    include_str!("../../../recipes/official/express-rate-limit-express/recipe.json"),
    include_str!("../../../recipes/official/express-validator-express/recipe.json"),
    include_str!("../../../recipes/official/fastify-plugin-fastify/recipe.json"),
    include_str!("../../../recipes/official/filament-laravel-php/recipe.json"),
    include_str!("../../../recipes/official/formbody-fastify/recipe.json"),
    include_str!("../../../recipes/official/futures-actix-web/recipe.json"),
    include_str!("../../../recipes/official/futures-axum/recipe.json"),
    include_str!("../../../recipes/official/futures-poem/recipe.json"),
    include_str!("../../../recipes/official/futures-rocket/recipe.json"),
    include_str!("../../../recipes/official/futures-warp/recipe.json"),
    include_str!("../../../recipes/official/go-redis-chi/recipe.json"),
    include_str!("../../../recipes/official/go-redis-echo/recipe.json"),
    include_str!("../../../recipes/official/go-redis-fiber/recipe.json"),
    include_str!("../../../recipes/official/go-redis-gin/recipe.json"),
    include_str!("../../../recipes/official/go-redis-gorilla-mux/recipe.json"),
    include_str!("../../../recipes/official/godotenv-chi/recipe.json"),
    include_str!("../../../recipes/official/godotenv-echo/recipe.json"),
    include_str!("../../../recipes/official/godotenv-fiber/recipe.json"),
    include_str!("../../../recipes/official/godotenv-gin/recipe.json"),
    include_str!("../../../recipes/official/godotenv-gorilla-mux/recipe.json"),
    include_str!("../../../recipes/official/gorm-chi/recipe.json"),
    include_str!("../../../recipes/official/gorm-echo/recipe.json"),
    include_str!("../../../recipes/official/gorm-fiber/recipe.json"),
    include_str!("../../../recipes/official/gorm-gin/recipe.json"),
    include_str!("../../../recipes/official/gorm-gorilla-mux/recipe.json"),
    include_str!("../../../recipes/official/helmet-express/recipe.json"),
    include_str!("../../../recipes/official/helmet-fastify/recipe.json"),
    include_str!("../../../recipes/official/hookform-resolvers-nextjs-app-router/recipe.json"),
    include_str!("../../../recipes/official/http-errors-express/recipe.json"),
    include_str!("../../../recipes/official/http-status-codes-express/recipe.json"),
    include_str!("../../../recipes/official/joi-express/recipe.json"),
    include_str!("../../../recipes/official/joi-nestjs/recipe.json"),
    include_str!("../../../recipes/official/jotai-nextjs-app-router/recipe.json"),
    include_str!("../../../recipes/official/jsonwebtoken-express/recipe.json"),
    include_str!("../../../recipes/official/jwt-chi/recipe.json"),
    include_str!("../../../recipes/official/jwt-echo/recipe.json"),
    include_str!("../../../recipes/official/jwt-fastify/recipe.json"),
    include_str!("../../../recipes/official/jwt-fiber/recipe.json"),
    include_str!("../../../recipes/official/jwt-gin/recipe.json"),
    include_str!("../../../recipes/official/jwt-gorilla-mux/recipe.json"),
    include_str!("../../../recipes/official/jwt-nestjs/recipe.json"),
    include_str!("../../../recipes/official/laravel-activitylog/recipe.json"),
    include_str!("../../../recipes/official/laravel-cashier/recipe.json"),
    include_str!("../../../recipes/official/laravel-debugbar/recipe.json"),
    include_str!("../../../recipes/official/laravel-fortify/recipe.json"),
    include_str!("../../../recipes/official/laravel-horizon/recipe.json"),
    include_str!("../../../recipes/official/laravel-ide-helper/recipe.json"),
    include_str!("../../../recipes/official/laravel-medialibrary/recipe.json"),
    include_str!("../../../recipes/official/laravel-octane/recipe.json"),
    include_str!("../../../recipes/official/laravel-pail/recipe.json"),
    include_str!("../../../recipes/official/laravel-permission/recipe.json"),
    include_str!("../../../recipes/official/laravel-query-builder/recipe.json"),
    include_str!("../../../recipes/official/laravel-reverb/recipe.json"),
    include_str!("../../../recipes/official/laravel-sanctum/recipe.json"),
    include_str!("../../../recipes/official/laravel-scout/recipe.json"),
    include_str!("../../../recipes/official/laravel-socialite/recipe.json"),
    include_str!("../../../recipes/official/laravel-telescope/recipe.json"),
    include_str!("../../../recipes/official/laravel-translatable/recipe.json"),
    include_str!("../../../recipes/official/limiter-chi/recipe.json"),
    include_str!("../../../recipes/official/limiter-echo/recipe.json"),
    include_str!("../../../recipes/official/limiter-fiber/recipe.json"),
    include_str!("../../../recipes/official/limiter-gin/recipe.json"),
    include_str!("../../../recipes/official/limiter-gorilla-mux/recipe.json"),
    include_str!("../../../recipes/official/lit-astro/recipe.json"),
    include_str!("../../../recipes/official/livewire-laravel-php/recipe.json"),
    include_str!("../../../recipes/official/logrus-chi/recipe.json"),
    include_str!("../../../recipes/official/logrus-echo/recipe.json"),
    include_str!("../../../recipes/official/logrus-fiber/recipe.json"),
    include_str!("../../../recipes/official/logrus-gin/recipe.json"),
    include_str!("../../../recipes/official/logrus-gorilla-mux/recipe.json"),
    include_str!("../../../recipes/official/lucide-react-nextjs-app-router/recipe.json"),
    include_str!("../../../recipes/official/markdoc-astro/recipe.json"),
    include_str!("../../../recipes/official/mdx-astro/recipe.json"),
    include_str!("../../../recipes/official/mongodb-fastify/recipe.json"),
    include_str!("../../../recipes/official/mongoose-nestjs/recipe.json"),
    include_str!("../../../recipes/official/morgan-express/recipe.json"),
    include_str!("../../../recipes/official/multer-express/recipe.json"),
    include_str!("../../../recipes/official/multipart-fastify/recipe.json"),
    include_str!("../../../recipes/official/mysql-chi/recipe.json"),
    include_str!("../../../recipes/official/mysql-echo/recipe.json"),
    include_str!("../../../recipes/official/mysql-fastify/recipe.json"),
    include_str!("../../../recipes/official/mysql-fiber/recipe.json"),
    include_str!("../../../recipes/official/mysql-gin/recipe.json"),
    include_str!("../../../recipes/official/mysql-gorilla-mux/recipe.json"),
    include_str!("../../../recipes/official/netlify-astro/recipe.json"),
    include_str!("../../../recipes/official/next-intl-nextjs-app-router/recipe.json"),
    include_str!("../../../recipes/official/next-themes-nextjs-app-router/recipe.json"),
    include_str!("../../../recipes/official/node-astro/recipe.json"),
    include_str!("../../../recipes/official/partytown-astro/recipe.json"),
    include_str!("../../../recipes/official/passport-express/recipe.json"),
    include_str!("../../../recipes/official/passport-nestjs/recipe.json"),
    include_str!("../../../recipes/official/pgx-chi/recipe.json"),
    include_str!("../../../recipes/official/pgx-echo/recipe.json"),
    include_str!("../../../recipes/official/pgx-fiber/recipe.json"),
    include_str!("../../../recipes/official/pgx-gin/recipe.json"),
    include_str!("../../../recipes/official/pgx-gorilla-mux/recipe.json"),
    include_str!("../../../recipes/official/pino-express/recipe.json"),
    include_str!("../../../recipes/official/pint-laravel-php/recipe.json"),
    include_str!("../../../recipes/official/platform-express-nestjs/recipe.json"),
    include_str!("../../../recipes/official/postgres-fastify/recipe.json"),
    include_str!("../../../recipes/official/pq-chi/recipe.json"),
    include_str!("../../../recipes/official/pq-echo/recipe.json"),
    include_str!("../../../recipes/official/pq-fiber/recipe.json"),
    include_str!("../../../recipes/official/pq-gin/recipe.json"),
    include_str!("../../../recipes/official/pq-gorilla-mux/recipe.json"),
    include_str!("../../../recipes/official/preact-astro/recipe.json"),
    include_str!("../../../recipes/official/rate-limit-fastify/recipe.json"),
    include_str!("../../../recipes/official/react-astro/recipe.json"),
    include_str!("../../../recipes/official/react-hook-form-nextjs-app-router/recipe.json"),
    include_str!("../../../recipes/official/recharts-nextjs-app-router/recipe.json"),
    include_str!("../../../recipes/official/redis-actix-web/recipe.json"),
    include_str!("../../../recipes/official/redis-axum/recipe.json"),
    include_str!("../../../recipes/official/redis-fastify/recipe.json"),
    include_str!("../../../recipes/official/redis-poem/recipe.json"),
    include_str!("../../../recipes/official/redis-rocket/recipe.json"),
    include_str!("../../../recipes/official/redis-warp/recipe.json"),
    include_str!("../../../recipes/official/reflect-metadata-nestjs/recipe.json"),
    include_str!("../../../recipes/official/reqwest-actix-web/recipe.json"),
    include_str!("../../../recipes/official/reqwest-axum/recipe.json"),
    include_str!("../../../recipes/official/reqwest-poem/recipe.json"),
    include_str!("../../../recipes/official/reqwest-rocket/recipe.json"),
    include_str!("../../../recipes/official/reqwest-warp/recipe.json"),
    include_str!("../../../recipes/official/rss-astro/recipe.json"),
    include_str!("../../../recipes/official/rxjs-nestjs/recipe.json"),
    include_str!("../../../recipes/official/schedule-nestjs/recipe.json"),
    include_str!("../../../recipes/official/sea-orm-actix-web/recipe.json"),
    include_str!("../../../recipes/official/sea-orm-axum/recipe.json"),
    include_str!("../../../recipes/official/sea-orm-poem/recipe.json"),
    include_str!("../../../recipes/official/sea-orm-rocket/recipe.json"),
    include_str!("../../../recipes/official/sea-orm-warp/recipe.json"),
    include_str!("../../../recipes/official/sensible-fastify/recipe.json"),
    include_str!("../../../recipes/official/serde-actix-web/recipe.json"),
    include_str!("../../../recipes/official/serde-axum/recipe.json"),
    include_str!("../../../recipes/official/serde-poem/recipe.json"),
    include_str!("../../../recipes/official/serde-rocket/recipe.json"),
    include_str!("../../../recipes/official/serde-warp/recipe.json"),
    include_str!("../../../recipes/official/sitemap-astro/recipe.json"),
    include_str!("../../../recipes/official/solid-js-astro/recipe.json"),
    include_str!("../../../recipes/official/sonner-nextjs-app-router/recipe.json"),
    include_str!("../../../recipes/official/sqlite3-chi/recipe.json"),
    include_str!("../../../recipes/official/sqlite3-echo/recipe.json"),
    include_str!("../../../recipes/official/sqlite3-fiber/recipe.json"),
    include_str!("../../../recipes/official/sqlite3-gin/recipe.json"),
    include_str!("../../../recipes/official/sqlite3-gorilla-mux/recipe.json"),
    include_str!("../../../recipes/official/sqlx-actix-web/recipe.json"),
    include_str!("../../../recipes/official/sqlx-axum/recipe.json"),
    include_str!("../../../recipes/official/sqlx-chi/recipe.json"),
    include_str!("../../../recipes/official/sqlx-echo/recipe.json"),
    include_str!("../../../recipes/official/sqlx-fiber/recipe.json"),
    include_str!("../../../recipes/official/sqlx-gin/recipe.json"),
    include_str!("../../../recipes/official/sqlx-gorilla-mux/recipe.json"),
    include_str!("../../../recipes/official/sqlx-poem/recipe.json"),
    include_str!("../../../recipes/official/sqlx-rocket/recipe.json"),
    include_str!("../../../recipes/official/sqlx-warp/recipe.json"),
    include_str!("../../../recipes/official/starlight-astro/recipe.json"),
    include_str!("../../../recipes/official/static-fastify/recipe.json"),
    include_str!("../../../recipes/official/svelte-astro/recipe.json"),
    include_str!("../../../recipes/official/swag-chi/recipe.json"),
    include_str!("../../../recipes/official/swag-echo/recipe.json"),
    include_str!("../../../recipes/official/swag-fiber/recipe.json"),
    include_str!("../../../recipes/official/swag-gin/recipe.json"),
    include_str!("../../../recipes/official/swag-gorilla-mux/recipe.json"),
    include_str!("../../../recipes/official/swagger-fastify/recipe.json"),
    include_str!("../../../recipes/official/swagger-nestjs/recipe.json"),
    include_str!("../../../recipes/official/swagger-ui-express-express/recipe.json"),
    include_str!("../../../recipes/official/swagger-ui-fastify/recipe.json"),
    include_str!("../../../recipes/official/swr-nextjs-app-router/recipe.json"),
    include_str!("../../../recipes/official/tailwind-merge-nextjs-app-router/recipe.json"),
    include_str!("../../../recipes/official/tailwindcss-astro/recipe.json"),
    include_str!("../../../recipes/official/tailwindcss-nextjs-app-router/recipe.json"),
    include_str!("../../../recipes/official/tanstack-react-query-nextjs-app-router/recipe.json"),
    include_str!("../../../recipes/official/terminus-nestjs/recipe.json"),
    include_str!("../../../recipes/official/testify-chi/recipe.json"),
    include_str!("../../../recipes/official/testify-echo/recipe.json"),
    include_str!("../../../recipes/official/testify-fiber/recipe.json"),
    include_str!("../../../recipes/official/testify-gin/recipe.json"),
    include_str!("../../../recipes/official/testify-gorilla-mux/recipe.json"),
    include_str!("../../../recipes/official/testing-nestjs/recipe.json"),
    include_str!("../../../recipes/official/thiserror-actix-web/recipe.json"),
    include_str!("../../../recipes/official/thiserror-axum/recipe.json"),
    include_str!("../../../recipes/official/thiserror-poem/recipe.json"),
    include_str!("../../../recipes/official/thiserror-rocket/recipe.json"),
    include_str!("../../../recipes/official/thiserror-warp/recipe.json"),
    include_str!("../../../recipes/official/throttler-nestjs/recipe.json"),
    include_str!("../../../recipes/official/tokio-actix-web/recipe.json"),
    include_str!("../../../recipes/official/tokio-axum/recipe.json"),
    include_str!("../../../recipes/official/tokio-poem/recipe.json"),
    include_str!("../../../recipes/official/tokio-rocket/recipe.json"),
    include_str!("../../../recipes/official/tokio-warp/recipe.json"),
    include_str!("../../../recipes/official/tower-http-actix-web/recipe.json"),
    include_str!("../../../recipes/official/tower-http-axum/recipe.json"),
    include_str!("../../../recipes/official/tower-http-poem/recipe.json"),
    include_str!("../../../recipes/official/tower-http-rocket/recipe.json"),
    include_str!("../../../recipes/official/tower-http-warp/recipe.json"),
    include_str!("../../../recipes/official/tracing-actix-web/recipe.json"),
    include_str!("../../../recipes/official/tracing-axum/recipe.json"),
    include_str!("../../../recipes/official/tracing-poem/recipe.json"),
    include_str!("../../../recipes/official/tracing-rocket/recipe.json"),
    include_str!("../../../recipes/official/tracing-subscriber-actix-web/recipe.json"),
    include_str!("../../../recipes/official/tracing-subscriber-axum/recipe.json"),
    include_str!("../../../recipes/official/tracing-subscriber-poem/recipe.json"),
    include_str!("../../../recipes/official/tracing-subscriber-rocket/recipe.json"),
    include_str!("../../../recipes/official/tracing-subscriber-warp/recipe.json"),
    include_str!("../../../recipes/official/tracing-warp/recipe.json"),
    include_str!("../../../recipes/official/typeorm-nestjs/recipe.json"),
    include_str!("../../../recipes/official/utoipa-actix-web/recipe.json"),
    include_str!("../../../recipes/official/utoipa-axum/recipe.json"),
    include_str!("../../../recipes/official/utoipa-poem/recipe.json"),
    include_str!("../../../recipes/official/utoipa-rocket/recipe.json"),
    include_str!("../../../recipes/official/utoipa-warp/recipe.json"),
    include_str!("../../../recipes/official/uuid-actix-web/recipe.json"),
    include_str!("../../../recipes/official/uuid-axum/recipe.json"),
    include_str!("../../../recipes/official/uuid-chi/recipe.json"),
    include_str!("../../../recipes/official/uuid-echo/recipe.json"),
    include_str!("../../../recipes/official/uuid-fiber/recipe.json"),
    include_str!("../../../recipes/official/uuid-gin/recipe.json"),
    include_str!("../../../recipes/official/uuid-gorilla-mux/recipe.json"),
    include_str!("../../../recipes/official/uuid-poem/recipe.json"),
    include_str!("../../../recipes/official/uuid-rocket/recipe.json"),
    include_str!("../../../recipes/official/uuid-warp/recipe.json"),
    include_str!("../../../recipes/official/validator-actix-web/recipe.json"),
    include_str!("../../../recipes/official/validator-axum/recipe.json"),
    include_str!("../../../recipes/official/validator-chi/recipe.json"),
    include_str!("../../../recipes/official/validator-echo/recipe.json"),
    include_str!("../../../recipes/official/validator-fiber/recipe.json"),
    include_str!("../../../recipes/official/validator-gin/recipe.json"),
    include_str!("../../../recipes/official/validator-gorilla-mux/recipe.json"),
    include_str!("../../../recipes/official/validator-poem/recipe.json"),
    include_str!("../../../recipes/official/validator-rocket/recipe.json"),
    include_str!("../../../recipes/official/validator-warp/recipe.json"),
    include_str!("../../../recipes/official/vercel-astro/recipe.json"),
    include_str!("../../../recipes/official/viper-chi/recipe.json"),
    include_str!("../../../recipes/official/viper-echo/recipe.json"),
    include_str!("../../../recipes/official/viper-fiber/recipe.json"),
    include_str!("../../../recipes/official/viper-gin/recipe.json"),
    include_str!("../../../recipes/official/viper-gorilla-mux/recipe.json"),
    include_str!("../../../recipes/official/vue-astro/recipe.json"),
    include_str!("../../../recipes/official/websocket-fastify/recipe.json"),
    include_str!("../../../recipes/official/winston-express/recipe.json"),
    include_str!("../../../recipes/official/x-crypto-chi/recipe.json"),
    include_str!("../../../recipes/official/x-crypto-echo/recipe.json"),
    include_str!("../../../recipes/official/x-crypto-fiber/recipe.json"),
    include_str!("../../../recipes/official/x-crypto-gin/recipe.json"),
    include_str!("../../../recipes/official/x-crypto-gorilla-mux/recipe.json"),
    include_str!("../../../recipes/official/zap-chi/recipe.json"),
    include_str!("../../../recipes/official/zap-echo/recipe.json"),
    include_str!("../../../recipes/official/zap-fiber/recipe.json"),
    include_str!("../../../recipes/official/zap-gin/recipe.json"),
    include_str!("../../../recipes/official/zap-gorilla-mux/recipe.json"),
    include_str!("../../../recipes/official/zod-express/recipe.json"),
    include_str!("../../../recipes/official/zod-fastify/recipe.json"),
    include_str!("../../../recipes/official/zod-nextjs-app-router/recipe.json"),
    include_str!("../../../recipes/official/zustand-nextjs-app-router/recipe.json"),
];

#[derive(Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(super) enum Framework {
    Astro,
    LaravelPhp,
    NextjsAppRouter,
    Express,
    Nestjs,
    Fastify,
    Axum,
    ActixWeb,
    Rocket,
    Warp,
    Poem,
    Gin,
    Echo,
    Fiber,
    Chi,
    GorillaMux,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(super) enum Step {
    InstallDependencies,
    AstroTailwindVite,
    AstroTailwindStylesheet,
    AstroTailwindEntry,
    FilamentInstallPanel,
    LaravelMigrate,
    FilamentCreateUser,
    AstroReact,
    AstroVue,
    AstroSvelte,
    AstroSolidJs,
    AstroPreact,
    AstroAlpinejs,
    AstroMdx,
    AstroMarkdoc,
    AstroLit,
    AstroPartytown,
    AstroCloudflare,
    AstroNetlify,
    AstroVercel,
    AstroNode,
    AstroSitemap,
    NextTailwindPostcss,
    NextTailwindStylesheet,
    DashildPrismaGenerator,
    DashildPrismaGenerate,
    DashildInitNone,
    DashildInitBetterAuth,
    DashildDoctor,
    DashildMigrate,
}

impl Step {
    pub(super) fn is_astro_network_step(self) -> bool {
        matches!(
            self,
            Self::AstroReact
                | Self::AstroVue
                | Self::AstroSvelte
                | Self::AstroSolidJs
                | Self::AstroPreact
                | Self::AstroAlpinejs
                | Self::AstroMdx
                | Self::AstroMarkdoc
                | Self::AstroLit
                | Self::AstroPartytown
                | Self::AstroCloudflare
                | Self::AstroNetlify
                | Self::AstroVercel
                | Self::AstroNode
                | Self::AstroSitemap
        )
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Compatibility {
    min: String,
    before: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Recipe {
    schema: u32,
    pub id: String,
    pub version: String,
    pub package: String,
    #[serde(default)]
    aliases: Vec<String>,
    pub framework: Framework,
    compatibility: Compatibility,
    #[serde(default, deserialize_with = "unique_dependencies")]
    pub dependencies: BTreeMap<String, String>,
    #[serde(default, deserialize_with = "unique_dependencies")]
    pub dev_dependencies: BTreeMap<String, String>,
    pub steps: Vec<Step>,
    #[serde(default)]
    presentation: Option<Presentation>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Presentation {
    title: String,
    color: Option<Color>,
    #[serde(default)]
    art: Vec<String>,
}

#[derive(Clone, Copy, Deserialize)]
#[serde(rename_all = "snake_case")]
enum Color {
    Red,
    Green,
    Yellow,
    Blue,
    Magenta,
    Cyan,
}

pub(super) struct Source {
    pub source: RecipeSource,
    pub input: String,
    pub recipe: Recipe,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RecipeSummary {
    pub id: String,
    pub version: String,
    pub package: String,
    pub aliases: Vec<String>,
    pub framework: String,
}

pub(super) fn select(package: &str, path: Option<&Path>, root: &Path) -> Result<Source, String> {
    if let Some(path) = path {
        let source = load_file(path)?;
        return if source.recipe.matches(package) {
            Ok(source)
        } else {
            Err(format!(
                "Recipe {} targets {}, not {package:?}.",
                source.recipe.id, source.recipe.package
            ))
        };
    }

    let mut matches = Vec::new();
    for input in BUILT_INS {
        let recipe = Recipe::parse(input)?;
        if recipe.matches(package) {
            matches.push(Source {
                source: RecipeSource::Bundled,
                input: (*input).into(),
                recipe,
            });
        }
    }
    if matches.len() > 1 {
        let preferred = preferred_frameworks(root);
        if !preferred.is_empty() {
            let filtered: Vec<_> = std::mem::take(&mut matches)
                .into_iter()
                .filter(|source| preferred.contains(&source.recipe.framework_name()))
                .collect();
            if filtered.len() == 1 {
                return Ok(filtered.into_iter().next().expect("one recipe"));
            }
            if !filtered.is_empty() {
                matches = filtered;
            }
        }
    }
    match matches.len() {
        0 => Err(format!(
            "No built-in integration recipe for {package:?}. Specify a local recipe with --recipe."
        )),
        1 => Ok(matches.into_iter().next().expect("one recipe")),
        _ => Err(
            "Multiple built-in recipes match. Select a framework with a matching project or use a local recipe."
                .into(),
        ),
    }
}

/// Choose installed frameworks for recipes whose package name is shared
/// across frameworks (for example `tailwindcss/astro` and
/// `tailwindcss/nextjs-app-router`). This is read-only.
pub fn preferred_frameworks(root: &Path) -> Vec<&'static str> {
    let mut preferred = Vec::new();
    for project in porto_adapters::detect(root) {
        for framework in project.frameworks {
            let name = match (framework.id, framework.router) {
                ("nextjs", Some("app")) => "nextjs_app_router",
                ("nextjs", _) => continue,
                ("astro", _) => "astro",
                ("express", _) => "express",
                ("nestjs", _) => "nestjs",
                ("fastify", _) => "fastify",
                ("axum", _) => "axum",
                ("actix_web", _) => "actix_web",
                ("rocket", _) => "rocket",
                ("warp", _) => "warp",
                ("poem", _) => "poem",
                ("gin", _) => "gin",
                ("echo", _) => "echo",
                ("fiber", _) => "fiber",
                ("chi", _) => "chi",
                ("gorilla_mux", _) => "gorilla_mux",
                _ => continue,
            };
            if !preferred.contains(&name) {
                preferred.push(name);
            }
        }
    }
    preferred
}

pub(super) fn load_file(path: &Path) -> Result<Source, String> {
    let path = path
        .canonicalize()
        .map_err(|error| format!("Cannot resolve recipe {}: {error}", path.display()))?;
    let metadata = path
        .metadata()
        .map_err(|error| format!("Cannot inspect recipe: {error}"))?;
    if !metadata.is_file() || metadata.len() > MAX_RECIPE_BYTES {
        return Err(format!(
            "Recipe must be a regular file of at most {MAX_RECIPE_BYTES} bytes."
        ));
    }
    let mut input = String::new();
    File::open(&path)
        .and_then(|file| file.take(MAX_RECIPE_BYTES + 1).read_to_string(&mut input))
        .map_err(|error| format!("Cannot read recipe: {error}"))?;
    if input.len() as u64 > MAX_RECIPE_BYTES {
        return Err(format!("Recipe exceeds {MAX_RECIPE_BYTES} bytes."));
    }
    let recipe = Recipe::parse(&input)?;
    Ok(Source {
        source: RecipeSource::Local(path),
        input,
        recipe,
    })
}

pub(super) fn from_remote(input: String) -> Result<Source, String> {
    if input.len() as u64 > MAX_RECIPE_BYTES {
        return Err(format!("Remote recipe exceeds {MAX_RECIPE_BYTES} bytes."));
    }
    let recipe = Recipe::parse(&input)?;
    Ok(Source {
        source: RecipeSource::Remote,
        input,
        recipe,
    })
}

pub(super) fn inspect_content(input: &str) -> Result<RecipeSummary, String> {
    if input.len() as u64 > MAX_RECIPE_BYTES {
        return Err(format!("Recipe exceeds {MAX_RECIPE_BYTES} bytes."));
    }
    Ok(Recipe::parse(input)?.summary())
}

impl Recipe {
    fn summary(&self) -> RecipeSummary {
        RecipeSummary {
            id: self.id.clone(),
            version: self.version.clone(),
            package: self.package.clone(),
            aliases: self.aliases(),
            framework: self.framework_name().into(),
        }
    }

    pub fn aliases(&self) -> Vec<String> {
        self.aliases.clone()
    }

    pub fn framework_name(&self) -> &'static str {
        match self.framework {
            Framework::Astro => "astro",
            Framework::LaravelPhp => "laravel_php",
            Framework::NextjsAppRouter => "nextjs_app_router",
            Framework::Express => "express",
            Framework::Nestjs => "nestjs",
            Framework::Fastify => "fastify",
            Framework::Axum => "axum",
            Framework::ActixWeb => "actix_web",
            Framework::Rocket => "rocket",
            Framework::Warp => "warp",
            Framework::Poem => "poem",
            Framework::Gin => "gin",
            Framework::Echo => "echo",
            Framework::Fiber => "fiber",
            Framework::Chi => "chi",
            Framework::GorillaMux => "gorilla_mux",
        }
    }

    pub fn regular_dependencies_in_order(&self) -> impl Iterator<Item = (&str, &str)> {
        let primary = self
            .dependencies
            .get(&self.package)
            .map(|version| (self.package.as_str(), version.as_str()));
        primary.into_iter().chain(
            self.dependencies
                .iter()
                .filter(|(name, _)| *name != &self.package)
                .map(|(name, version)| (name.as_str(), version.as_str())),
        )
    }

    pub fn dev_dependencies_in_order(&self) -> impl Iterator<Item = (&str, &str)> {
        let primary = self
            .dev_dependencies
            .get(&self.package)
            .map(|version| (self.package.as_str(), version.as_str()));
        primary.into_iter().chain(
            self.dev_dependencies
                .iter()
                .filter(|(name, _)| *name != &self.package)
                .map(|(name, version)| (name.as_str(), version.as_str())),
        )
    }

    pub(super) fn parse(input: &str) -> Result<Self, String> {
        let recipe: Self =
            serde_json::from_str(input).map_err(|error| format!("Invalid recipe JSON: {error}"))?;
        recipe.validate()?;
        Ok(recipe)
    }

    pub(super) fn matches(&self, package: &str) -> bool {
        self.package == package || self.aliases.iter().any(|alias| alias == package)
    }

    fn validate(&self) -> Result<(), String> {
        if self.schema != 1 {
            return Err("Unsupported recipe schema; expected 1.".into());
        }
        let id_parts: Vec<_> = self.id.split('/').collect();
        if !(2..=3).contains(&id_parts.len())
            || !id_parts.iter().all(|part| is_slug(part))
            || exact_version(&self.version).is_none()
        {
            return Err(
                "Use a namespaced recipe ID and a stable three-component recipe version.".into(),
            );
        }
        if self.aliases.len() > 8
            || self.aliases.iter().enumerate().any(|(index, alias)| {
                !is_slug(alias) || alias == &self.package || self.aliases[..index].contains(alias)
            })
        {
            return Err("Recipe aliases must be distinct lowercase slugs.".into());
        }
        let (Some(min), Some(before)) = (
            exact_version(&self.compatibility.min),
            exact_version(&self.compatibility.before),
        ) else {
            return Err("Compatibility bounds must be stable three-component versions.".into());
        };
        if min >= before {
            return Err("Compatibility min must precede before.".into());
        }
        if self.dependencies.len() > 32
            || self.dev_dependencies.len() > 32
            || (!self.dependencies.contains_key(&self.package)
                && !self.dev_dependencies.contains_key(&self.package))
            || self
                .dependencies
                .keys()
                .any(|name| self.dev_dependencies.contains_key(name))
        {
            return Err(
                "Declare the canonical recipe package in dependencies or dev_dependencies, without duplicates or more than 32 entries per map."
                    .into(),
            );
        }
        let manager = match self.framework {
            Framework::Astro
            | Framework::NextjsAppRouter
            | Framework::Express
            | Framework::Nestjs
            | Framework::Fastify => Manager::Npm,
            Framework::LaravelPhp => Manager::Composer,
            Framework::Axum
            | Framework::ActixWeb
            | Framework::Rocket
            | Framework::Warp
            | Framework::Poem => Manager::Cargo,
            Framework::Gin
            | Framework::Echo
            | Framework::Fiber
            | Framework::Chi
            | Framework::GorillaMux => Manager::Go,
        };
        for (name, version) in self.dependencies.iter().chain(&self.dev_dependencies) {
            if !AddPlan::new(Path::new("."), manager, name).is_ok_and(|plan| plan.args()[1] == name)
                || name.strip_prefix('@').unwrap_or(name).contains('@')
                || bounds(version).is_none()
            {
                return Err(format!(
                    "Use a canonical registry name and an exact version or caret constraint for dependency {name:?}."
                ));
            }
        }
        if self.steps.first() != Some(&Step::InstallDependencies)
            || self.steps.windows(2).any(|pair| pair[0] >= pair[1])
        {
            return Err(
                "Start with install_dependencies and list each step once in schema order.".into(),
            );
        }
        let extra = &self.steps[1..];
        match self.framework {
            Framework::Astro if !extra.is_empty() => {
                if extra
                    == [
                        Step::AstroTailwindVite,
                        Step::AstroTailwindStylesheet,
                        Step::AstroTailwindEntry,
                    ]
                {
                    if !self.dependency_major("tailwindcss", 4)
                        || !self.dependency_major("@tailwindcss/vite", 4)
                        || min < [5, 2, 0]
                        || before > [8, 0, 0]
                    {
                        return Err("Astro wiring requires the three Tailwind steps, both Tailwind 4 dependencies, and compatibility within Astro 5.2–7.x.".into());
                    }
                } else if extra.len() == 1 && extra[0].is_astro_network_step() {
                    if min < [7, 5, 0] || before > [8, 0, 0] {
                        return Err(
                            "These Astro 7 integration steps require compatibility within Astro 7.5.x."
                                .into(),
                        );
                    }
                    let requirements = astro_step_requirements(extra[0])
                        .ok_or("Unsupported Astro integration step for this recipe.".to_owned())?;
                    for (package, major) in requirements {
                        if !self.dependency_major(package, *major) {
                            return Err(format!(
                                "Astro step {:?} requires a compatible {package} {}.x dependency.",
                                extra[0], major
                            ));
                        }
                    }
                } else {
                    return Err(
                        "Astro recipes may use either the Tailwind trio or one supported Astro integration step."
                            .into(),
                    );
                }
            }
            Framework::LaravelPhp
                if !extra.is_empty()
                    && (extra.iter().any(|step| *step < Step::FilamentInstallPanel)
                        || !self.dependency_major("filament/filament", 5)
                        || min < [11, 28, 0]
                        || before > [14, 0, 0]) =>
            {
                return Err("Laravel Artisan steps require Filament 5 and compatibility within Laravel 11.28–13.x.".into());
            }
            Framework::NextjsAppRouter if !extra.is_empty() => {
                if extra == [Step::NextTailwindPostcss, Step::NextTailwindStylesheet] {
                    if !self.dependency_major("tailwindcss", 4)
                        || !self.dependency_major("@tailwindcss/postcss", 4)
                        || min < [15, 0, 0]
                        || before > [17, 0, 0]
                    {
                        return Err("Next.js Tailwind wiring requires Tailwind 4 dependencies and compatibility within Next.js 15–16.".into());
                    }
                } else if is_dashild_sequence(extra) {
                    let better_auth = extra.contains(&Step::DashildInitBetterAuth);
                    for package in [
                        "@dashild/core",
                        "@dashild/admin",
                        "@dashild/prisma",
                        "@dashild/cli",
                        "@prisma/client",
                        "prisma",
                    ] {
                        if !self.has_dependency(package) {
                            return Err(format!(
                                "Dashild recipes must declare {package} in dependencies or dev_dependencies."
                            ));
                        }
                    }
                    if !self.dependency_major("@prisma/client", 7)
                        || !self.dependency_major("prisma", 7)
                        || (better_auth && !self.dependency_major("better-auth", 1))
                        || min < [15, 0, 0]
                        || before > [17, 0, 0]
                    {
                        return Err(
                            "Dashild recipes require Prisma 7, compatibility within Next.js 15–16, and a compatible better-auth dependency for the Better Auth step."
                                .into(),
                        );
                    }
                } else {
                    return Err(
                        "Next.js recipes use either the two Tailwind steps or the ordered Dashild step sequence."
                            .into(),
                    );
                }
            }
            Framework::Express
            | Framework::Nestjs
            | Framework::Fastify
            | Framework::Axum
            | Framework::ActixWeb
            | Framework::Rocket
            | Framework::Warp
            | Framework::Poem
            | Framework::Gin
            | Framework::Echo
            | Framework::Fiber
            | Framework::Chi
            | Framework::GorillaMux
                if !extra.is_empty() =>
            {
                return Err(
                    "This framework currently supports dependency recipes using install_dependencies only."
                        .into(),
                );
            }
            _ => {}
        }
        if let Some(presentation) = &self.presentation {
            if presentation.title.trim().is_empty()
                || !printable_ascii(&presentation.title, 64)
                || presentation.art.len() > 8
                || !presentation
                    .art
                    .iter()
                    .all(|line| printable_ascii(line, 72))
            {
                return Err("Presentation requires a printable ASCII title (64 bytes max) and up to 8 printable ASCII art lines (72 bytes each).".into());
            }
        }
        Ok(())
    }

    fn has_dependency(&self, package: &str) -> bool {
        self.dependencies.contains_key(package) || self.dev_dependencies.contains_key(package)
    }

    fn dependency_major(&self, package: &str, major: u32) -> bool {
        self.dependencies
            .get(package)
            .or_else(|| self.dev_dependencies.get(package))
            .and_then(|constraint| bounds(constraint))
            .is_some_and(|(lo, hi)| {
                lo.core[0] == major
                    && hi
                        <= BoundVersion {
                            core: [major + 1, 0, 0],
                            pre: None,
                        }
            })
    }

    pub fn compatible(&self, observed: &str) -> bool {
        let (Some(min), Some(before)) = (
            exact_version(&self.compatibility.min),
            exact_version(&self.compatibility.before),
        ) else {
            return false;
        };
        bounds(observed).is_some_and(|(lo, hi)| {
            min <= lo.core
                && hi
                    <= BoundVersion {
                        core: before,
                        pre: None,
                    }
        })
    }

    pub fn presentation(&self) -> Option<RecipePresentation> {
        self.presentation
            .as_ref()
            .map(|presentation| RecipePresentation {
                title: presentation.title.clone(),
                art: presentation.art.clone(),
                color: presentation.color.map(|color| match color {
                    Color::Red => RecipeColor::Red,
                    Color::Green => RecipeColor::Green,
                    Color::Yellow => RecipeColor::Yellow,
                    Color::Blue => RecipeColor::Blue,
                    Color::Magenta => RecipeColor::Magenta,
                    Color::Cyan => RecipeColor::Cyan,
                }),
            })
    }
}

fn is_dashild_sequence(steps: &[Step]) -> bool {
    let rest = match steps {
        [
            Step::DashildPrismaGenerator,
            Step::DashildPrismaGenerate,
            Step::DashildInitNone,
            rest @ ..,
        ]
        | [
            Step::DashildPrismaGenerator,
            Step::DashildPrismaGenerate,
            Step::DashildInitBetterAuth,
            rest @ ..,
        ] => rest,
        _ => return false,
    };
    rest == [Step::DashildDoctor] || rest == [Step::DashildDoctor, Step::DashildMigrate]
}

fn astro_step_requirements(step: Step) -> Option<&'static [(&'static str, u32)]> {
    Some(match step {
        Step::AstroReact => &[("@astrojs/react", 7), ("react", 19), ("react-dom", 19)],
        Step::AstroVue => &[("@astrojs/vue", 7), ("vue", 3)],
        Step::AstroSvelte => &[("@astrojs/svelte", 9), ("svelte", 5)],
        Step::AstroSolidJs => &[
            ("@astrojs/solid-js", 8),
            ("solid-js", 2),
            ("@solidjs/web", 2),
        ],
        Step::AstroPreact => &[("@astrojs/preact", 6), ("preact", 11)],
        Step::AstroAlpinejs => &[
            ("@astrojs/alpinejs", 1),
            ("alpinejs", 3),
            ("@types/alpinejs", 3),
        ],
        Step::AstroMdx => &[("@astrojs/mdx", 8)],
        Step::AstroMarkdoc => &[("@astrojs/markdoc", 2)],
        Step::AstroLit => &[
            ("@astrojs/lit", 4),
            ("lit", 3),
            ("@webcomponents/template-shadowroot", 0),
        ],
        Step::AstroPartytown => &[("@astrojs/partytown", 2)],
        Step::AstroCloudflare => &[("@astrojs/cloudflare", 15), ("cf", 1)],
        Step::AstroNetlify => &[("@astrojs/netlify", 8)],
        Step::AstroVercel => &[("@astrojs/vercel", 12)],
        Step::AstroNode => &[("@astrojs/node", 11)],
        Step::AstroSitemap => &[("@astrojs/sitemap", 3)],
        _ => return None,
    })
}

fn printable_ascii(text: &str, max: usize) -> bool {
    text.len() <= max && text.bytes().all(|byte| (b' '..=b'~').contains(&byte))
}

pub(super) fn is_exact(value: &str) -> bool {
    parse_version(value).is_some_and(|(_, count, _)| count == 3)
}

pub(super) fn satisfies(observed: &str, wanted: &str) -> bool {
    if !wanted.starts_with('^')
        && parse_version(wanted).is_some_and(|(_, count, pre)| count == 3 && pre.is_some())
    {
        return exact_dependency(observed) == exact_dependency(wanted);
    }
    match (bounds(observed), bounds(wanted)) {
        (Some((a, b)), Some((min, max))) => min <= a && b <= max,
        _ => false,
    }
}

fn is_slug(value: &str) -> bool {
    !value.is_empty()
        && value.len() <= 64
        && value
            .bytes()
            .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'-')
}

fn exact_version(value: &str) -> Option<Version> {
    let (version, count, pre) = parse_version(value)?;
    (count == 3 && pre.is_none()).then_some(version)
}

fn exact_dependency(value: &str) -> Option<BoundVersion> {
    let (core, count, pre) = parse_version(value)?;
    (count == 3).then_some(BoundVersion { core, pre })
}

fn parse_version(value: &str) -> Option<(Version, usize, Option<String>)> {
    let value = value
        .split_once('+')
        .map_or(value, |(before, _metadata)| before);
    let (value, pre) = match value.split_once('-') {
        Some((core, pre)) => {
            if pre.is_empty()
                || pre.split('.').any(|part| {
                    part.is_empty()
                        || !part
                            .bytes()
                            .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-')
                })
            {
                return None;
            }
            (core, Some(pre.to_owned()))
        }
        None => (value, None),
    };
    let mut version = [0; 3];
    let mut count = 0;
    for (index, part) in value.split('.').enumerate() {
        if part.is_empty()
            || (part.starts_with('0') && part.len() > 1)
            || !part.bytes().all(|byte| byte.is_ascii_digit())
        {
            return None;
        }
        *version.get_mut(index)? = part.parse().ok()?;
        count += 1;
    }
    Some((version, count, pre))
}

#[derive(Clone, PartialEq, Eq)]
struct BoundVersion {
    core: Version,
    pre: Option<String>,
}

impl PartialOrd for BoundVersion {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for BoundVersion {
    fn cmp(&self, other: &Self) -> Ordering {
        self.core
            .cmp(&other.core)
            .then_with(|| match (&self.pre, &other.pre) {
                (None, None) => Ordering::Equal,
                (None, Some(_)) => Ordering::Greater,
                (Some(_), None) => Ordering::Less,
                (Some(left), Some(right)) => compare_prerelease(left, right),
            })
    }
}

fn compare_prerelease(left: &str, right: &str) -> Ordering {
    let mut left_parts = left.split('.');
    let mut right_parts = right.split('.');
    loop {
        match (left_parts.next(), right_parts.next()) {
            (None, None) => return Ordering::Equal,
            (None, Some(_)) => return Ordering::Less,
            (Some(_), None) => return Ordering::Greater,
            (Some(a), Some(b)) => {
                let a_numeric = a.bytes().all(|byte| byte.is_ascii_digit());
                let b_numeric = b.bytes().all(|byte| byte.is_ascii_digit());
                let order = match (a_numeric, b_numeric) {
                    (true, true) => a
                        .parse::<u64>()
                        .unwrap_or(u64::MAX)
                        .cmp(&b.parse::<u64>().unwrap_or(u64::MAX)),
                    (true, false) => Ordering::Less,
                    (false, true) => Ordering::Greater,
                    (false, false) => a.cmp(b),
                };
                if order != Ordering::Equal {
                    return order;
                }
            }
        }
    }
}

// For stable versions only. Exact versions use the next patch as an exclusive bound.
fn bounds(value: &str) -> Option<(BoundVersion, BoundVersion)> {
    let caret = value.starts_with('^');
    let (lo, count, pre) = parse_version(value.strip_prefix('^').unwrap_or(value))?;
    let lower = BoundVersion { core: lo, pre };
    let digit = if caret {
        lo.iter()
            .position(|part| *part != 0)
            .unwrap_or(count - 1)
            .min(count - 1)
    } else if count < 3 {
        // Bare partials are wildcard versions, e.g. 4.1 means [4.1, 4.2).
        count - 1
    } else {
        // Exact versions use the next patch as their exclusive bound.
        2
    };
    let mut hi = lo;
    hi[digit] = hi[digit].checked_add(1)?;
    hi[digit + 1..].fill(0);
    Some((
        lower,
        BoundVersion {
            core: hi,
            pre: None,
        },
    ))
}

fn unique_dependencies<'de, D: Deserializer<'de>>(
    deserializer: D,
) -> Result<BTreeMap<String, String>, D::Error> {
    struct Dependencies;
    impl<'de> Visitor<'de> for Dependencies {
        type Value = BTreeMap<String, String>;
        fn expecting(&self, formatter: &mut std::fmt::Formatter) -> std::fmt::Result {
            formatter.write_str("a map of unique registry package names and version constraints")
        }
        fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Self::Value, A::Error> {
            let mut dependencies = BTreeMap::new();
            while let Some((name, version)) = map.next_entry::<String, String>()? {
                if dependencies.insert(name, version).is_some() {
                    return Err(de::Error::custom("duplicate recipe dependency"));
                }
            }
            Ok(dependencies)
        }
    }
    deserializer.deserialize_map(Dependencies)
}
