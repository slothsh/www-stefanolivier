APP_NAME=website-stefanolivier
APP_ENV=production
{{ with secret "kv/data/default/website-stefanolivier-staging/app" }}
APP_KEY={{ .Data.data.key | toJSON }}
{{ end }}
APP_DEBUG=false
APP_URL=https://staging.stefanolivier.com

SERVER_HOST=0.0.0.0
SERVER_PORT=8000

LOG_CHANNEL=stderr
LOG_LEVEL=info

DB_CONNECTION=postgres
{{ with service "database" }}
DATABASE_URL=postgres://app@{{ (index . 0).Address }}:{{ (index . 0).Port }}/stefanolivier?sslmode=verify-ca&sslrootcert=/secrets/certs/postgres-ca.crt&sslcert=/secrets/certs/postgres.crt&sslkey=/secrets/certs/postgres.key
{{ end }}

SESSION_DRIVER=file
SESSION_COOKIE=website_staging_session
SESSION_LIFETIME=120
SESSION_ENCRYPT=true
SESSION_SECURE_COOKIE=true
CACHE_STORE=memory
QUEUE_CONNECTION=sync
BROADCAST_CONNECTION=log
FILESYSTEM_DISK=local

MAIL_MAILER=smtp
MAIL_HOST=smtp.stefanolivier.com
MAIL_EHLO_HOST=mail.stefanolivier.com
MAIL_PORT=465
MAIL_ENCRYPTION=smtps
MAIL_TIMEOUT=10
{{ with secret "kv/data/default/website-stefanolivier-staging/email" }}
MAIL_FROM_ADDRESS={{ .Data.data.username | toJSON }}
MAIL_USERNAME={{ .Data.data.username | toJSON }}
MAIL_PASSWORD={{ .Data.data.password | toJSON }}
{{ end }}
{{ with secret "kv/data/default/website-stefanolivier-staging/certs/smtp" }}
MAIL_CA_CERT={{ .Data.data.ca | toJSON }}
{{ end }}
MAIL_FROM_NAME="Website"
MAIL_ME_ADDRESS="hello@stefanolivier.com"

INERTIA_SSR=true
