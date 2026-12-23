<div align="center">

<img src="frontend/public/brand/logo.svg" alt="AeroStatus logo" width="120" />

# AeroStatus

[![Rust](https://img.shields.io/badge/Rust-1.80%2B-000000?logo=rust&logoColor=white)](https://www.rust-lang.org/)
[![Axum](https://img.shields.io/badge/Axum-0.7-6E4A7E)](https://github.com/tokio-rs/axum)
[![Next.js](https://img.shields.io/badge/Next.js-16-000000?logo=nextdotjs&logoColor=white)](https://nextjs.org/)
[![PostgreSQL](https://img.shields.io/badge/PostgreSQL-16%2B-4169E1?logo=postgresql&logoColor=white)](https://www.postgresql.org/)
[![Redis](https://img.shields.io/badge/Redis-7-DC382D?logo=redis&logoColor=white)](https://redis.io/)
[![Docker pulls](https://img.shields.io/docker/pulls/hampternom/aerostatus-backend?logo=docker&logoColor=white)](https://hub.docker.com/r/hampternom/aerostatus-backend)
[![License](https://img.shields.io/github/license/Hampter-0/AeroStatus?color=blue)](https://github.com/Hampter-0/AeroStatus/blob/main/LICENSE)
[![Docs](https://img.shields.io/badge/docs-aerostatus.nl%2Fdocs-1678C2?logo=readthedocs&logoColor=white)](https://aerostatus.nl/docs/)

**A self-hosted status page with uptime monitoring, incidents and maintenance.**

AeroStatus checks your websites, servers, databases, mail and game servers, shows their uptime per day for the last 60 days,
and lets you post incidents and planned maintenance from a small admin panel.

Runs with Docker Compose next to Postgres and Redis. You set it up in the browser and change everything from the panel.

**[Documentation](https://aerostatus.nl/docs/)** - **[Website](https://aerostatus.nl)** - **[Releases](https://github.com/Hampter-0/AeroStatus/releases)**

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/screenshots/status-page.png" />
  <source media="(prefers-color-scheme: light)" srcset="docs/screenshots/status-page-light.png" />
  <img src="docs/screenshots/status-page.png" alt="AeroStatus status page" width="720" />
</picture>

</div>

## Features

- Public status page with daily uptime bars, incidents and maintenance
- Incidents with their real start and end time: fill in Ended at to add one that is already over, date an update back, or move the end afterwards. Updates dated back send no notifications. A critical incident turns its days red and counts as downtime
- HTTP(S) checks with status codes and keywords, TCP ports, DNS records, ping, Docker containers, servers (CPU, memory, disk space, drive health and GPUs, with limits and graphs), databases (Postgres, MySQL, SQL Server, MongoDB, Redis), MQTT and Kafka, gRPC, SNMP, RADIUS, pages in a real browser, game servers (Minecraft, Source, Steam) and mail servers (SMTP, IMAP, POP3), plus a warning before an HTTPS certificate runs out
- Admin panel at `/manage`: services and groups, incidents, maintenance, branding, users and roles with fine-grained permissions, activity log, live backend logs
- Sign in with a password or a passkey, see and sign out your sessions
- Light and dark mode, visitor-chosen timezone
- Three themes with your own colours and a live preview, and code themes with your own CSS, HTML and JavaScript
- Public JSON status API and SVG status badges
- Notifications by Discord, Slack, your own webhook and email when a service goes down or comes back, and for incidents and maintenance, with your own wording per message
- Security emails when someone changes their password, email address, passkeys or two-factor sign-in
- Link previews for Discord, Slack and social media that show the live status, incident or maintenance
- Rust backend (Axum, Postgres, Redis) and a Next.js frontend

## Screenshots

<table>
  <tr>
    <td><img src="docs/screenshots/dashboard.png" alt="Admin dashboard with response times" /></td>
    <td><img src="docs/screenshots/incident.png" alt="Incident with its update timeline" /></td>
  </tr>
  <tr>
    <td align="center">Admin dashboard</td>
    <td align="center">Incident timeline</td>
  </tr>
  <tr>
    <td><img src="docs/screenshots/users.png" alt="Users with their roles and sign-in security" /></td>
    <td><img src="docs/screenshots/role.png" alt="A role with its permissions" /></td>
  </tr>
  <tr>
    <td align="center">Users, roles and sign-in security</td>
    <td align="center">Permissions per role</td>
  </tr>
  <tr>
    <td><img src="docs/screenshots/integrations.png" alt="Integrations for Discord, Slack, webhooks and email" /></td>
    <td><img src="docs/screenshots/template.png" alt="A message template with a live preview" /></td>
  </tr>
  <tr>
    <td align="center">Integrations</td>
    <td align="center">Message templates</td>
  </tr>
  <tr>
    <td><img src="docs/screenshots/themes.png" alt="Themes with a light and a dark version" /></td>
    <td><img src="docs/screenshots/code-themes.png" alt="Code themes with your own CSS, HTML and JavaScript" /></td>
  </tr>
  <tr>
    <td align="center">Themes</td>
    <td align="center">Code themes</td>
  </tr>
  <tr>
    <td><img src="docs/screenshots/profile.png" alt="Profile with passkeys and two-factor sign-in" /></td>
    <td><img src="docs/screenshots/backups.png" alt="Backups with schedule, download and restore" /></td>
  </tr>
  <tr>
    <td align="center">Passkeys and two-factor sign-in</td>
    <td align="center">Backups</td>
  </tr>
  <tr>
    <td><img src="docs/screenshots/activity.png" alt="Activity log with filters" /></td>
    <td><img src="docs/screenshots/help.png" alt="Help page with install checks" /></td>
  </tr>
  <tr>
    <td align="center">Activity log</td>
    <td align="center">Help and install checks</td>
  </tr>
  <tr>
    <td><img src="docs/screenshots/status-page-mobile.png" alt="Status page on a phone" /></td>
    <td><img src="docs/screenshots/login.png" alt="Sign-in page" /></td>
  </tr>
  <tr>
    <td align="center">Status page on a phone</td>
    <td align="center">Sign-in</td>
  </tr>
</table>

## Install with Docker

You need a Linux server with Docker and the Compose plugin. Postgres and Redis come with AeroStatus.

```bash
mkdir aerostatus && cd aerostatus
curl -O https://raw.githubusercontent.com/Hampter-0/AeroStatus/main/deploy/docker-compose.yml
curl -o .env https://raw.githubusercontent.com/Hampter-0/AeroStatus/main/deploy/.env.example
```

Start it. The database password and keys are made on the first start:

```bash
docker compose up -d
```

Open `http://your-server:3000/manage` and follow the setup. It asks for a one-time code from the logs (`docker compose logs backend`), so nobody else can claim your install. HTTPS takes two lines in `.env`, see [reverse proxy and HTTPS](https://aerostatus.nl/docs/guide/reverse-proxy).

## Documentation

Everything else is on **[aerostatus.nl/docs](https://aerostatus.nl/docs/)**:

- [Installation](https://aerostatus.nl/docs/guide/installation), with your own Postgres
- [Reverse proxy and HTTPS](https://aerostatus.nl/docs/guide/reverse-proxy), with nginx, Caddy and Cloudflare
- [Updating](https://aerostatus.nl/docs/guide/updating) and [configuration](https://aerostatus.nl/docs/guide/configuration)
- [Monitoring](https://aerostatus.nl/docs/features/monitoring), [incidents and maintenance](https://aerostatus.nl/docs/features/incidents) and [notifications](https://aerostatus.nl/docs/features/notifications)
- [Users, roles and admins](https://aerostatus.nl/docs/features/users) and [sign-in security](https://aerostatus.nl/docs/features/sign-in)
- [Backups](https://aerostatus.nl/docs/features/backups) and the [status API and badges](https://aerostatus.nl/docs/features/api)
- [Command line](https://aerostatus.nl/docs/reference/cli) and [troubleshooting](https://aerostatus.nl/docs/reference/troubleshooting)
- [Development](https://aerostatus.nl/docs/reference/development): running it from source and releasing images

The docs live in [aerostat-docs](https://github.com/Hampter-0/aerostat-docs). Found a mistake? Every page has an edit link.

## License

AeroStatus is released under the [MIT License](LICENSE).
