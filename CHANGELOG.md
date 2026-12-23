# Changelog

What changed in each release. The GitHub release for a version shows its section here; a version without a section falls back to the commit messages.

Add a section per release, newest first, with the version as the heading (`## 1.2.3`). Use `###` headings inside it, for example New, Fixes and Changes.

## 0.48.0

**AeroStat is now called AeroStatus**, like its address aerostatus.nl. You don't have to do anything. Update like always, and your data, sign-ins, API keys and settings stay.

### Changes

- **New name everywhere**: the panel, the status page, emails, the docs and the command line, which is now `aerostatus cli`.
- **New images**: `hampternom/aerostatus-backend` and `hampternom/aerostatus-frontend`. The old images get every update too, so an older `docker-compose.yml` keeps working.
- **New names for settings, metrics, API keys and the webhook signature.** They start with `AEROSTATUS_`, `aerostatus_` and `X-AeroStatus-Signature`. The old names keep working for now.
- **The default site name** is AeroStatus. A status page that was still called AeroStat gets the new name too. A name you chose yourself stays.

### Good to know

- Don't add `COMPOSE_PROJECT_NAME`, `DB_USER` or `DB_NAME` from the new `.env.example` to an existing install. Docker finds your data by those names.
- Checks and webhooks now introduce themselves as `AeroStatus/0.48.0`. Update your firewall if it lets them through by name.

All old and new names are in [From AeroStat to AeroStatus](https://aerostatus.nl/docs/guide/updating#from-aerostat-to-aerostatus).

## 0.47.0

### New

- **Server figures on the status page.** Show visitors the CPU, memory, disk space or network traffic of a server, next to its uptime bars. Choose per server under **Status page** which ones. Everything is off by default, also for servers you already have. Visitors only get the latest numbers. The host name, system, disk names, sizes, graphs and warnings stay in the panel.

### Changes

- **No fonts from Google.** The fonts now come from your own server, so opening the status page no longer sends the visitor's address to Google. They also show on a network without internet.
- **Lighter pages.** The code editor in the panel only loads on pages that use it, and the list of timezones is no longer part of every page a visitor opens.
- **Updated dependencies**, among them Next.js 16.5.

## 0.46.0

### New

- **Check your servers.** The new check type **Server (CPU, memory, disk)** reads node_exporter on Linux or windows_exporter on Windows. The page of the service shows CPU, memory, disk space and network, with graphs of a day, week, month and year.
- **Limits with a warning.** Choose from which percentage CPU, memory and disks give a warning, 90% by default. A server over a limit stays up, so it doesn't count as downtime. A short peak stays quiet, a warning needs three checks in a row.
- **Drives and GPUs.** Add smartctl_exporter for the health and temperature of drives, and nvidia_gpu_exporter for the usage, memory and temperature of GPUs. A drive that says it is failing always gives a warning.
- **New notification: Server limits.** It is on where **A service goes down** is on. The wording can be changed like the other messages.
- **Only for you.** Figures and warnings show in the panel, never on the status page. A new server starts hidden from the status page.

Exporters have no password of their own. Only let AeroStat reach their port, see [Servers](https://aerostatus.nl/docs/features/monitoring#servers) in the docs.

### Fixes

- **A host name that doesn't exist.** HTTP checks said "It did not answer" for an address that can't be found. They now say "The address could not be found".

## 0.45.0

### New

- **Check a page in a real browser.** The new check type **Page in a real browser** opens a page with its scripts and can look for a word on it, so you notice when the site answers but stays blank. It needs the optional browser container. Download the new docker-compose.yml once and add `browser` to `COMPOSE_PROFILES`.
- **Message brokers.** MQTT checks can sign in and wait for a message on a topic. Kafka checks ask a broker which requests it knows.
- **More databases.** SQL Server and MongoDB, without a password.
- **Network devices and sign-in servers.** SNMP v2c checks read one value from a switch, printer or UPS and can compare it. RADIUS checks use the shared secret.
- **gRPC services.** Asks the standard health service, for the whole server or one service.
- **Steam server list.** For game servers that don't answer a server info query. Needs a Steam Web API key.
- **TLS for MQTT, Kafka, MongoDB and gRPC**, with a switch for self-signed certificates.

### Changes

- **A saved password stays with its kind of check.** When you change the check type of a service, the password or token of the old type is removed instead of sent to the new address.

- **See how far an update is.** After **Update now** the Updates tab shows the steps: start, download, restart. The button is gone while an update runs, so you can't start it twice. The page reloads by itself when the update is done and says which version runs now.
- **Why an update failed.** Admins see the last lines of the output when an update from the panel fails. When the update finished but the version stayed the same, the page says to check `AEROSTAT_VERSION`.

## 0.44.1

### New

- **One incident for everything that is down.** When two or more services are down without an incident, the dashboard has a button that opens a new incident with all of them filled in.

### Fixes

- **Docker container checks keep working after Update now.** An update from the panel started the backend with the Docker socket as its Docker address instead of the proxy, so every Docker container check went down with "The Docker socket /var/run/docker.sock is not available". The backend now uses the proxy when there is no socket. The updater in docker-compose.yml no longer passes on the wrong address.
- **Docker hosts in the settings.** The Test button has its normal size again and the result shows below the host.

## 0.44.0

### New

- **More than one status page.** Add extra status pages under **Status pages** in the panel, like one per product or customer. You pick the services of each page, and visitors only see those, with the incidents and maintenance that affect them. The API, badges, share images and live updates of a page follow the same rule. Your current page stays the main page and keeps working as it did.
- **Its own address.** An extra page opens at `/s/` and its path, or on a domain of its own. The panel stays on the main address.
- **Its own look and rules.** Each page has its own name, description, contact link, theme, accent colour, logo, favicon and notices. It can ask for its own password and have its own email subscribers, who only hear about the services on that page.
- **Pick the pages per service.** The Status page part of a service lists the extra pages, so you can put it on more than one.
- **New permissions** to view, add, edit and delete status pages. The Subscribers list says which page someone signed up on.
- **More domains with the Caddy from the compose file.** `AEROSTAT_DOMAIN` can hold several domains, separated by commas. Download the new docker-compose.yml once to use it.

### Changes

- **Hidden services stay hidden everywhere.** An incident or maintenance that only affects services that are not on the main page no longer shows there, and the API no longer lists the ids of those services.

## 0.43.0

### New

- **Maintenance posts its own updates.** An In progress update is added when maintenance starts and a Completed update when it ends, so the timeline and the icons always match the status. Maintenance that already ended without one gets it during the update.
- **All planned maintenance on the status page.** The first three planned windows show at the top, with a link to the rest, instead of only the nearest one.
- **Still down after a resolved incident.** The overview lists services that never came back after their incident was resolved, with a button to reopen it. Resolving an incident while a service is still down asks to confirm first.
- **Updates from the panel: on or off.** System → Updates says whether the updater container runs, with a link to how to turn it on.

### Changes

- **View as only looks.** Nothing can be changed while you view the panel as someone else. Forms are switched off and the backend refuses every change.
- **Theme header and footer HTML** only show on the status page, never in the panel. CSS and JavaScript still work in both.
- **Clearer maintenance times.** Updates say when they were posted, and the maintenance history shows the planned time of every window.

### Fixes

- **Recurring maintenance moved.** Posting Completed or In progress before the planned time also moved the next window of the series and changed its length. The series now keeps the planned time and length.
- **Affected services list** on incident and maintenance pages opens on the right side at once instead of jumping up.
- **Spacing** of the invite page, the open invites, the user page and the incident and maintenance lists in the panel.

## 0.42.1

### Fixes

- **Status page hung after updating to 0.42.0.** With many services the status page could take every Redis connection and wait on itself, so the page and the panel stopped answering. Redis connections now go back to the pool right away, and a request that can't get one gives up after 5 seconds instead of waiting forever.
- **Update now stopped AeroStat halfway.** The updater container recreated itself during an update, which ended the update after the app was already shut down. It now updates everything except itself. Download the new docker-compose.yml once to get this fix.

## 0.42.0

### New

- **Live updates.** The status page, the panel overview and the check log update as soon as something happens, instead of every minute or only on reload. A service going down, a new incident or a change in the panel shows up within seconds, and "Last checked" follows every check. Pages stop listening while their tab is in the background and catch up when you come back.
- **API keys for private status pages.** API keys now have scopes. Tick **Status API** when you make a key, and scripts and other sites can read the status API with it while the status page is private. Existing keys keep reading /metrics.

### Changes

- **Less work when nothing happens.** The status page no longer reloads every minute, only when something changed, with a fallback every 5 minutes for the uptime bars. Redis does its background housekeeping once a second instead of ten times, which uses about a tenth of the CPU while idle.
- **Faster pages.** Panel and status pages load their data side by side instead of one after the other, and the signed-in user and status are fetched once per page instead of twice. Settings are kept in memory, uptime bars are cached for 30 seconds, and the check history has a better index. Saving a check result, signing in to the panel and the /metrics endpoint all need fewer database queries.
- **Quicker restarts.** On start, AeroStat only works out the days of uptime history that are missing instead of the last two months.
- **Gentler cleanup.** Old check results are removed in small batches, so checks never wait on the daily cleanup.
- **More database connections.** The backend can now open 20 Postgres connections instead of 5. Set `DATABASE_MAX_CONNECTIONS` to change it.

## 0.41.0

### New

- **Private status page.** Settings → General → Private status page. Turn it on and set one password, and visitors have to enter it before they see anything. A cookie keeps them in for 30 days, and a new password logs everyone out. Signed-in panel users get in without it. While the page is private, its API, badges and share images are closed too, updates by email are off and search engines are asked to skip it. The status page stays public until you turn this on.
- **Alert webhooks.** A new check type that Grafana, Alertmanager or Zabbix send their alerts to. The service is down while an alert fires and up again once it is resolved. Other tools can send JSON with a status like down or up and a message.
- **PagerDuty.** A new notification channel. A service going down opens an alert, and it is resolved when the service is back. Incidents open an alert until they are resolved.
- **View as.** Admins can view the panel as someone else, from their page under Users, to see what they see. Admins can view everyone but other admins and the owner, the owner can also view admins. A banner shows it, **Stop viewing** in the account menu goes back, and it ends after an hour. Security settings can't be changed meanwhile, and the activity log notes both the start and the stop.
- **Update from the panel.** An optional updater container installs a new version when an admin presses Update now under System → Updates. It has full access to Docker, so it is off until you start it with `docker compose --profile updater up -d`.
- **Uptime in the status API.** Every service in `GET /api/status`, and `GET /api/status?service=<id>`, now has `uptime` with the last 24 hours, 7, 30 and 90 days, in percent with two decimals, or `null` while a period has no checks. It is the same number as the uptime badge, which now also takes `period=90d`.
- **How long logs are kept.** Settings → Monitoring → Logs sets the days for the activity log, the deliveries and the check details.
- **New CLI commands.** `clear-logs` deletes the activity log, deliveries or check details, all of them or only older entries, after you type the name to confirm. `clear-cache` rebuilds the cached uptime and response times. `logout-all` signs everyone out. `unblock` now also takes `all` to lift every sign-in block.

### Fixed

- **Safe mode behind a proxy.** Turning safe mode on or off no longer sends you to the internal address of the container.
- **Uptime badges** are now rounded to two decimals instead of cut off, so they match the status API.

## 0.40.0

### New

- **Drag to sort.** Grab a service or group anywhere with the mouse, or by its handle on a phone, and drag it to a new place, also into another group. The card follows the pointer and the others slide out of the way. Press Escape to cancel. On the keyboard, focus the handle, press Space and use the arrow keys. The up and down buttons are gone.
- **Select more services at once.** Tick services, or a whole group, then move them to a group, pause, resume or delete them in one go. Ctrl-click (Cmd on a Mac) a service to add it to the selection, Shift-click picks a range. Drag a selection to move it all together.
- **A page per service.** Opening a service shows its uptime over 24 hours, 30 days and a year, its average response time, a response-time graph from a day to a year, its checks and its events: going down, coming back, slow periods, incidents and maintenance. The settings moved to the **Settings** tab.
- **Clone a service.** **Clone** on a service makes a copy with the same settings, secrets included.
- **Clear check history.** Starts a service fresh, without its old checks, uptime days and slow periods. Incidents and maintenance stay.

### Changes

- **Lists fold in.** Groups on the services page look like the status page, with their status, and fold with a click. **Collapse all** and **Expand all** do them all. The lists on the incidents and maintenance pages fold too, and long lists show the first 10. Lists across the panel use the same blocks as the status page. The panel remembers it in your browser.
- **Response times per group on the dashboard.** Each group has the same graph as the status page, with a day, week, month or year range and a pick of one service. The first group is open, the others open with a click.
- The plastic badge style is gone. Flat, flat-square and for-the-badge stay.

## 0.39.0

### New

- **Recurring maintenance.** Pick **Every week**, **Every month** or a **Cron schedule** under **Repeats**, in its own timezone. When a window ends, the next one is planned with the same details and the usual message goes out. A window at 02:00 stays at 02:00 when the clocks change.
- **Team call on incidents.** Paste a link from Zoom, Teams or Meet, or start a Jitsi call with one click. Everyone in the panel gets a **Join call** button. Visitors never see it.
- **Invite people.** **Invite user** on the **Users** page sends an email with a link, with the roles and permissions you picked. They choose their own username and password. Without email, copy the link yourself. A link works once and runs out after 7 days. **Open invites** lists the ones nobody used yet, with **Withdraw**.
- **Check log.** **System → Check log** lists every check of every service, with filters for down or up, one service, dates and search, like the activity log. **Test now** on a service now saves its result there too.
- **Team calendar.** A **Calendar** card under **Settings → Notifications → Integrations** gives one address for Google Calendar, Outlook or Apple Calendar. Planned maintenance shows up there by itself, also changes and cancellations. Hidden services stay out unless you turn on **Show hidden services**.
- **Your own header.** **Replace the default header** uses the header HTML of your code theme instead of the top bar. Put `{{ subscribe_button }}` where the **Updates by email** button goes.
- **More on the status page per service.** A description under the name, a link on the name, and **Show on status page** to check a service for yourself only.
- **More per group.** **Open by default** opens a group on the status page right away, and **Show on status page** hides a whole group.
- **More badges.** Uptime over 1, 7 or 30 days, the average response time and the days left on the certificate, in four styles: flat, flat-square, plastic and for-the-badge. The **Badge** card builds the link.
- **Subscriber emails are templates.** The confirmation email and the emails after confirming or changing choices can be edited under **Message templates**.

### Changes

- **Layered history cards.** The incident and maintenance history shows each month as a card. Every incident and maintenance has its own date bar, its newest update and how many came before it. The whole entry lights up on hover and opens the details.
- **Dismiss on the dashboard.** The update notice, **Down without an incident** and **Certificates run out soon** can be dismissed, like the backup warning. They come back when something new shows up.
- **Test now shows a toast.** The result of **Test now** pops up like other messages, instead of a box on the page.
- **Faster degraded warnings.** AeroStat now looks at slow responses right after every check, and a service is back to normal after 2 good checks in a row. Its day in the uptime bars turns yellow at once. Team messages say "degraded performance", and the notice on the status page links to the slow service.
- **Send test message sends an email too**, to you, when email is set up.
- **The down icon is an exclamation mark** everywhere on the status page, like in the tooltips.
- **Recent checks are gone from the service pages.** They live in the check log now.
- **No stop line in the confirmation email.** Not confirming is enough.
- The affected services popup opens upwards when there is no room below.
- JSON blocks and email previews no longer scroll the page behind them.
- The slow test message under **Send test** is gone, and the database password tile under **Help** no longer shows a note.

### Fixes

- A service with **Resend every** set to 0 in the database couldn't be saved anymore.
- Security updates for the mail library (lettre 0.11.26) and the passkey signing libraries (ecdsa 0.17.1, p521 0.14.1).

## 0.38.2

### New

- **Pick what subscribers get.** The **Subscribers** page has a new **What they get** block with a checkbox per kind of email: a service goes down, a service is back up, the three incident emails and the four maintenance emails. Incidents and maintenance stay on by default, like before. Turn on down and back up and subscribers hear about an outage before anyone posts. They get a short public version without the error or the check log, and no reminders while it stays down.

### Changes

- **A stop link in the confirmation email.** Someone who changes their mind right away can click **Stop these emails** at the bottom, like in every update. It cancels the sign-up before it starts. Mail apps like Gmail also show their own unsubscribe button for it.
- **An email after confirming.** Right after clicking the link, visitors get a short email that says updates are on and what they picked, with the stop link at the bottom. Changing your choices later sends one too.
- **Sign up instead of subscribe.** The last two places that said "subscribe again" now say "sign up again".

## 0.38.1

### Fixes

- **The status page header fits again on tablets and small laptops.** With a long site name, a Contact link or the **Updates by email** button, the menu ran off the screen. The header now checks whether everything fits and switches to the menu button when it doesn't. A very long site name gets cut off with dots instead of pushing the rest away.
- **No more sideways scrolling on phones.** The hidden tooltips of the uptime bars stuck out past the edge of the screen, so phones made the whole status page wider than the screen. They now stay inside the card.

### Changes

- **Plainer words for email updates.** Visitors no longer see "subscription", which sounded like something to pay for. The emails and pages now say **Confirm your email**, **Updates are on** and **Stop email updates**, and the link at the bottom of every update email says **Stop these emails**.
- **README.** A new screenshot where everything is operational, a note that you set AeroStat up in the browser and the panel, and links split by dashes.

## 0.38.0

### New

- **Updates by email for visitors.** Turn on **Let visitors subscribe by email** under **Subscribers**, and the status page gets an **Updates by email** button. Visitors pick everything or only some groups, confirm with a link and get incidents and maintenance by email. Every email has an unsubscribe link. **Subscribers** in the panel lists every address, with search and remove.
- **Seven new channels.** Telegram, Microsoft Teams, Matrix, Signal (through signal-cli-rest-api), ntfy, Gotify and Pushover, each with its own card under **Settings → Notifications**, a test button and a switch. Tokens are stored encrypted and never shown again, and the delivery log shows these messages too.
- **Channels per service.** Under **Notifications** in the service form, send a service to every channel that is on, or only to the channels you tick. Incidents and maintenance go to the channels of the services they affect.
- **Resend for a single service.** **Resend every** in the service form repeats the down message while the service stays down, like groups already could.
- **Prometheus metrics.** `/metrics` shows the state, response time, uptime and certificate dates of every service, plus open incidents and maintenance, for Prometheus and Grafana. It needs an API key, made under **System → API keys** with an expiry date, and shown once with a ready-made `prometheus.yml` block.
- **Visitor statistics.** Pick Plausible, Umami, Matomo or Google Analytics under **Settings → General → Visitor statistics**. The script only goes on the status page, never on the panel.

### Changes

- **Degraded performance in yellow.** A slow service now shows as Degraded performance with a yellow icon, on the card, the group and at the top of the status page. **Partial outage** only shows when a service is really down, and **Major outage** when all of them are.
- **Clearer group editing.** **Edit** on a group opens a form with labels for the name, **Notify for the whole group** and **Resend every**, which only shows when notifying for the whole group is on. Saving closes the form.

## 0.37.0

### New

- **Heartbeat checks.** A new check type, **Heartbeat (push)**. Your service or cron job calls a secret push URL, and the service goes down when the calls stop for longer than its interval plus a little slack. Add `?status=down&msg=...` to report a problem yourself, or `ping=123` to show a response time. The service page shows the URL with ready-made curl and cron lines.
- **WebSocket checks.** Up when a `ws://` or `wss://` address accepts the WebSocket handshake.
- **Check a value in a JSON answer.** HTTP checks can look at a path like `data.status` or `checks[0].state` and expect a value, like `ok`. Leave the value empty and the path only has to be there.
- **Request options for HTTP checks.** Under **Request** in the service form: the method, headers, a body, Basic or bearer sign-in, ignoring certificate errors, how many redirects to follow, a proxy (http, https or socks5) and a client certificate for mTLS. Passwords, tokens and private keys are stored encrypted and never shown again.
- **When it counts as down, per service.** Under **When it counts as down**: a timeout, how many failed checks in a row before it counts as down, a shorter retry interval after a failed check, and **Upside down** for a port or page that must stay closed.
- **Pause and resume.** Pause a service on its page. No checks and no alerts while it is paused, the status page shows it as Paused, and the paused time doesn't count against its uptime.
- **Late checks notice.** The status page warns when services haven't been checked for a while, so visitors know the status may be out of date. Hide it under **Settings → Appearance** like the other notices.

### Fixes

- **"2 changes" on the Default theme that wouldn't go away.** An old `PRIMARY_COLOR` in `.env` came back as a change every time the page loaded, even when it was the standard colour. It now only counts until you save theme colours once, and the Light and Dark tabs show how many changes each has.
- **No gap above sticky table headers.** Scrolling the version history, sessions or backups no longer shows rows through a thin line above the header.
- **Clearer error when a check redirects too often.** It now says to raise **Follow redirects** instead of "It did not answer".

## 0.36.0

### New

- **Setup in the browser.** A new install opens a setup at `/manage`: your account, the name, address, timezone, logo and theme of the status page, then email with a test email, alerts in Discord or Slack and a first service. The last three can be skipped. No more `create-admin` on the command line, though it still works.
- **A one-time setup code.** AeroStat prints a code in its logs on start while no account exists, and the setup asks for it. So nobody else can claim a fresh install that is already online. It changes on every start until the first account exists.
- **No secrets to make by hand.** A small `init` service in the compose file makes a random database password, `SECRET_KEY` and `NEXT_SERVER_ACTIONS_ENCRYPTION_KEY` on the first start, in a `secrets` volume. Values in `.env` still win, so existing installs keep theirs.
- **Trusted proxies in the panel.** Under **Settings → General → Reverse proxy**, list the proxies whose `X-Forwarded-For` AeroStat believes, as IP addresses or ranges. **Add Cloudflare ranges** fills in Cloudflare's addresses, and the card shows your IP as AeroStat sees it. An empty list works like before.
- **HTTPS with Caddy from the compose file.** Set `AEROSTAT_DOMAIN`, add `caddy` to `COMPOSE_PROFILES` and Caddy gets and renews a free certificate.
- **Cloudflare Tunnel from the compose file.** Put the token in `CLOUDFLARE_TUNNEL_TOKEN` and add `tunnel` to `COMPOSE_PROFILES`. No open ports needed.
- **Health warning for the example database password.** **System → Health** warns when the database still uses `change_me` from an older `.env.example`. The docs explain how to change it.

### Changes

- **Shorter install.** Download two files, run `docker compose up -d`, open the page and paste the code. The installation guide shrank to match.
- **New `.env.example`.** `NEXT_SERVER_ACTIONS_ENCRYPTION_KEY`, `DB_PASSWORD` and `DATABASE_URL` are no longer required. Get the newest `docker-compose.yml` when you update, so the `init` service and the `secrets` volume are there.

## 0.35.2

### Fixes

- **Editing the newest maintenance update changes the status too.** Set the latest update in the timeline to **Completed** and the maintenance ends right away, just like when you post a new Completed update. Before, the status stayed on In progress. Editing an older update only changes its text and status in the timeline.
- **Leave without saving? in message templates.** Change a message template and click the back arrow or another page, and AeroStat asks first.
- **Leave without saving? also sees fields that change while you type.** Lists like permissions, check types and other fields that update the form on the fly now count as changes too. Change something back and the question goes away again.
- **The info icon on timeline updates sits at the top right.** On the incident and maintenance pages of the status page, the icon for affected services is now on the same line as the status, without the big gap under it.

### Changes

- **Preview for your profile photo.** After picking a photo under **Profile**, you see it right away with "Not saved yet" under it. Click **Upload** to save it or **Cancel** to keep your current photo.

## 0.35.1

### Fixes

- **Saving a theme works again.** Clicking **Save** in the bar under **Settings → Appearance** saved the theme, but the bar stayed and the normal Save button didn't come back. The bar now goes away after saving, also when you switch between themes a few times.
- **The colour from `PRIMARY_COLOR` only changes the Default theme.** Before, it replaced the button colour of every theme, so Nord and Hampternom got blue buttons after saving and it looked like nothing was saved.

### Changes

- **Leave without saving? on every form in the panel.** Change a field in a service, incident, user, role, your profile or any settings tab, then click another page or tab, and AeroStat asks first. Reloading or closing the tab asks too, with the browser's own message.

## 0.35.0

### New

- **Slow warnings with your own limit.** Every service has one field, **Slow above (ms)**. Above it, you get a warning and the service shows as slow on the status page. Leave it empty for no slow warnings. Messages say "API responds slowly: 2400 ms, limit 2000 ms".
- **Live colour preview.** Picking a theme or changing a colour under **Settings → Appearance** changes the panel right away. A bar at the bottom offers **Undo changes** and **Save**. Nothing is saved until you click Save.
- **Hampternom theme**, with a light and a dark version, next to Default and Nord. It uses the League Spartan font and lavender buttons.
- **Leave without saving?** When you have unsaved theme changes and click a link in the panel, AeroStat asks first. Closing or reloading the tab asks too.
- **Preview before upload.** Picking a logo or favicon under Settings shows it right away, marked as not saved yet, with Cancel next to Upload.
- **Dismiss** on the dashboard card about a failed backup. It comes back when a backup fails again.
- **Ready-made roles** for common jobs: Viewer, Editor, Incident manager, Maintenance planner, On call, Service manager, Support, Designer, System manager, User manager and Auditor. Roles you already have with the same name stay as they are.
- **Deliveries like Activity**: search, pages and 10, 25, 50 or 100 per page, with the message as coloured JSON.
- **Block private addresses** under **Settings → Monitoring**. Checks then can't reach your own network, like 192.168.x.x and localhost. Turn it on when people you don't fully trust can add services.
- **PostgreSQL version** under **System → Health**, with a warning below version 16.

### Changes

- **Three themes**: Default, Nord and Hampternom. Midnight, Dracula, Solarized and Gruvbox are gone. A status page that used one of them goes back to Default, and the colours changed for those themes go with them.
- **Slow warnings no longer compare with the usual response time.** The setting "Warn when a service answers X% slower than usual" is gone. Services that used it get a limit once, about twice their usual response time, so their warnings keep working. Change it per service whenever you like. Services with slow warnings turned off have no limit.
- The logo in emails goes along inside the email, so it shows right away, also when a mail app blocks images from the web.
- The logo on the status page and in emails links to the **Company URL** under Settings → General, when it is set.
- Owners and admins get the email about a new version by default. Turn it off on your Profile.
- Searching in **Activity** works while you type, like everywhere else.
- A code theme that adds CSS gets a notice under Appearance, since its colours win over the theme you pick.
- The texts at the two mail switches say what each one stops.
- During maintenance, the big circle at the top of the status page turns blue with the maintenance icon.
- The logo on the status page opens the Company URL in a new tab.
- **Reset layout to default** under Email asks first and confirms with a message.
- **Customize colours** opens on the mode you are using, light or dark.
- Checks sleep until the next service is due, so a quiet status page asks the database much less.
- Every check opens a new connection, so the response time includes connecting, like for a real visitor.
- Postgres and Redis get a health check every 30 seconds instead of every 5, and every second while they start. That saves CPU on a quiet server. This needs Docker Compose 2.20 or newer, check it with `docker compose version`. Download the new `docker-compose.yml` to get it.

### Security

- Checks never reach cloud metadata addresses like 169.254.169.254, also not through a host name or a redirect. Those addresses hand out secret keys on most cloud servers.
- When Redis can't be reached, sign-in limits keep working, counted in memory, instead of letting every attempt through. Health says so.

### Fixes

- The panel showed a new version as soon as it was tagged, a few minutes before its Docker images were ready. The update notice and the update email now wait until both images are on Docker Hub.
- Restoring a backup failed on your own Postgres when it is older than version 17, with an empty error. The backup tools in AeroStat write a setting that only Postgres 17 knows. That setting is left out now, so backups go back into Postgres 12 to 16 too.
- When a restore fails, the message now shows the real reason from the database, instead of an empty message.
- Deleting a service also removes it from the updates of incidents and maintenance, and from the cached uptime days.

## 0.34.3

### Fixes

- The email button in Gmail's dark mode on phones had a dark corner at the bottom right. Only the button's cell has a colour now, and the link fills it completely.

## 0.34.2

### Fixes

- The email button looks right in Gmail's dark mode. It showed a dark block inside a light border. The button is now built so every mail app shows it as one block.
- The Discord, Slack and webhook preview of a message template says that the details, like the status and the affected services, are added below your text. Use {{ affected }} to put the affected services in your own text.
- The text about passkeys on the Profile page had a semicolon. It is two sentences now.

### Changes

- The docs moved to [aerostatus.nl/docs](https://aerostatus.nl/docs/). The Help page and the README link there. Old links on docs.aerostatus.nl keep working.
- New screenshots in the README and the docs, also of the integrations, message templates and themes. The feature list in the README is up to date again.
- A [benchmark against Uptime Kuma](https://aerostatus.nl/docs/about/benchmarks).

## 0.34.1

### New

- **A switch on the Email card** under **Settings → Notifications**, like the other integrations. Turning it off stops notification emails for everyone. Account emails like reset links and sign-in codes are always sent.
- **Emails follow dark mode** in mail apps that support it. The default layout has dark colours for the background, the text and the button.

### Fixes

- The coloured bar at the top of notification emails is gone.
- The text on the email button was blue in some mail apps. It is white again.
- Previews and test emails of account emails show your own username instead of a sample name. The test email of a sign-in code or password reset now also shows the code or the button.
- Clicking a link in an email preview opened the page inside the preview. Links now open in a new tab, and sample links do nothing.

## 0.34.0

### New

- **Message templates** under **Settings → Notifications**: a list of every message with its subject and whether it is on. **Edit** opens a page per message:
  - the title and text for Discord, Slack and your webhook;
  - its own email, with a subject and a body in Markdown or HTML;
  - a live preview of the whole email, with your logo, filled in with sample values;
  - **Send test** and **Reset to default**. The fields start with the built-in code, so you change what is there.
  Write values like {{ service }} to fill in the details. Turn a message off to stop sending it.
- **Account emails have templates too**: password reset links, sign-in codes, the new sign-in email and the emails about account changes. Reset links and sign-in codes can't be turned off, because people need them to get in.
- **Themes** under **Settings → Appearance → Theme**: Default, Midnight, Nord, Dracula, Solarized and Gruvbox, each with a light and a dark version, for the status page and the panel. **Customize colours** changes single colours on top of the theme, with a live preview. Every theme keeps its own changes. This includes the accent colour for buttons and links, and the colour of hovered and selected items.
- **Code themes** under the new **Settings → Themes** tab: your own CSS, header HTML, footer HTML and JavaScript, saved as themes you turn on and off. A theme applies to the status page, the panel or both. If a theme breaks the panel, **/manage/safe** turns code themes off in the panel for your browser, so you can always fix it. **Upload zip** adds a theme from a zip and **Download** saves one as a zip, to share it or use it on another status page. Admins can use it right away. Give others the new Custom code permission only if you trust them completely.
- **Mail settings in the panel** under **Settings → Email**, like the SMTP settings in .env: host, port, username, password, encryption, from address and from name, plus **Disable mail** to stop all email. The password is stored encrypted and never shown. Without settings in the panel, the SMTP settings in .env are used as before.
- **Email layout** under **Settings → Email**: the header, footer and CSS around every email, with a live preview. The default is a clean layout with your logo at the top and a white card, the same for every email.
- **Integrations** under **Settings → Notifications** as cards with search and categories: Discord, Slack, your own webhook and email. **Configure** opens the settings of a channel, and its switch turns it off without losing them.
- **Hide “Powered by AeroStat”** under **Settings → Appearance → Footer**.
- **Code editor with colours** for every code field: the email layout, message templates and themes, with HTML, CSS, JavaScript and Markdown highlighting.
- **New sign-in email**: you get an email when someone signs in to your account from a place it has not been used from in the last 90 days, with the device and IP address.

### Changes

- **The accent colour moved into the theme** under **Customize colours**. An accent you set before is kept.
- **Major incidents are orange** instead of yellow, so minor (yellow), major (orange) and critical (red) are easy to tell apart, on the site and in Discord and Slack. Themes can change all three.
- **Every email looks the same**: notifications, reset links, sign-in codes, security emails and admin emails all use the email layout, with your logo (or the site name) at the top and a clear heading. Security emails list the time, IP address and device, with what to do if it was you and if it wasn't.
- **Mail settings moved** from System to **Settings → Email**.
- **System → Deliveries** no longer has the Only failed button. Failed messages still show with their error.

### Fixes

- The list of affected services on an incident or maintenance update opens when you point at the info button on a computer, and when you tap it on a phone. It no longer stays open while you move over the card.
- The spacing under the error on the dashboard's "The last backup failed" card.

## 0.33.0

### New

- **Notify for the whole group**, like a group monitor in Uptime Kuma: turn it on when you edit a group. You get one message when a service in the group goes down, nothing while the group stays down, and one message when everything in it works again. **Resend every (minutes)** repeats the down message while it lasts. Works for Discord, Slack, your webhook and email.
- **Slack**: paste an incoming webhook URL under **Settings → Notifications** to get the same messages as Discord.
- **Your own webhook**: a POST with JSON for every event, for your own scripts or tools like n8n. With a secret, every request is signed with HMAC-SHA256 in the `X-AeroStat-Signature` header.
- **Delivery log** under **System → Deliveries**: every message to Discord, Slack, your webhook and by email, with what was sent and why it failed. **View** shows the message or the email as it looked, **Retry** sends a failed one again. Kept for 30 days; security emails are never stored. Two new permissions, Delivery log and Send again, go to everyone who could change the notification settings.
- **SMTP, IMAP and POP3 checks** read the greeting of a mail server, over TLS on 465, 993 and 995 with a valid certificate. No password needed and no mail is sent.
- **Notices on the status page** under **Settings → Appearance**: choose which cards show at the top (down, slow, incidents, maintenance now, planned maintenance).
- The dashboard says when **the last backup failed**, with the error, until a newer backup works.
- **Send test message** goes to Discord, Slack and your webhook, and the slow response test to all of them and your email.

### Changes

- **Notifications in the panel are gone**, like other status pages: messages go to Discord, Slack, your webhook and email. The short messages after an action, like "Saved", stay.
- **Check for updates** reads GitHub's public releases feed instead of its API, so every click really checks and there is no limit to run into.

### Fixes

- The info button on an incident or maintenance update is no longer cut off at the bottom of the card.
- Long service names on the status page are shown in full on phones instead of being cut off.

## 0.32.4

### Changes

- **Check for updates** no longer makes you wait: click it as often as you like. Right after a check it shows that result again instead of asking GitHub, so it never runs into GitHub's limit.
- Updated more libraries to their newest major versions: authenticator app codes (totp-rs 6), random numbers for tokens and codes (rand 0.10), ping checks (surge-ping 0.9), request logging (tower-http 0.7) and TypeScript 6. Existing authenticator apps keep working; tests check that the codes match the standard.

## 0.32.3

### Changes

- Updated the libraries the backend is built on to their newest major versions: the web framework (axum 0.8), the database layer (sqlx 0.9), the Redis client, password hashing (argon2 0.6) and the encryption of authenticator app secrets (aes-gcm 0.11). Nothing changes for you: existing passwords, authenticator apps and databases keep working, and tests now check that they do.

## 0.32.2

### New

- Every service on the status page shows when it was last checked, next to its response time, since services can have different check intervals.
- The tooltip of a day in the uptime bars says how long a service was slower than usual that day, instead of "No problems".
- An info button on every update of an incident or maintenance shows which services it covered at that moment. Hover over it, or tap it on a phone.

### Changes

- Links like **Back to overview**, **Incident history** and **View status page** are grey with their arrow in a small box, instead of blue, on the status page and in the panel.
- The **Logs** tab under **System** is gone, like other self-hosted status pages do it. Read the logs on the server with `docker compose logs backend` (add `-f` to follow them live). The **View logs** permission is removed from all roles and users.

### Fixes

- **Check for updates** shows its "try again in a few seconds" message as an error instead of a success, and clicking again replaces the message instead of stacking the same one.
- **Check all** with no services says there is nothing to check yet.

### Security

- Updated libraries with known security problems: the email library (forged SMTP replies over STARTTLS, command injection and crashes from a bad mail server), TLS certificate checks, URL parsing and the DNS library used by DNS checks. Update soon if you send email or use DNS checks.

## 0.32.1

### Fixes

- The menu button of the status page on phones keeps its size when it turns into a cross.
- The status card on the panel dashboard no longer squeezes its text on narrow screens: **View status page** moves under the text instead.
- The status card says "Your service is online" instead of "1 services, all online".

## 0.32.0

### New

- **Check log** on every service page: the latest 10 checks with **Show more** for older ones, with their time, response time and status. A failed check shows why, and **Details** shows what came back: the status line, useful headers and the start of the page, or the technical error. Details are kept for a week.
- **Test now** on a service runs its check right away and shows the whole result. It is not saved and never sends a notification. You can test the same service once every 10 seconds.
- A "service down" message on Discord and by email links to the check log of that service.
- **Slow response warnings you can tune**: a service counts as slow when 3 of its last 5 checks were slow, so one hiccup stays quiet. Change both under **Settings → Monitoring**, down to 1 of 1 for a warning on every slow check. Per service you can add a fixed limit in ms, or turn the warnings off. Services are checked for this every minute instead of every 5.
- Slow services show **Slower than usual** in yellow on the status page, and their group shows **Slow**.
- **Send test** under **Settings → Notifications** shows how a slow response warning looks on Discord, by email and in your panel.
- **Company name and website** under **Settings → General**: the copyright line on the sign-in page shows your company and links to your own website.
- A page that doesn't exist in the panel shows a "Page not found" page in the panel's style once you're signed in.
- **Try again** button when the status page can't reach the backend.
- A colour picker for the accent colour with a colour field and a hue bar, and a calendar for every date and time field, instead of the browser's own.

### Changes

- Docker hosts have their own permission, **Docker hosts**. Everyone who could change the monitoring settings keeps it.
- Posting an update picks the status from a dropdown, like editing an update.
- The passkey button, soft buttons, the login notice and the focus rings of fields follow your accent colour.
- The phone menu of the status page shows a cross while it is open.
- `COMPOSE_PROFILES` in `.env` can hold `docker` next to `postgres`, so the normal update command also updates the Docker proxy.

### Fixes

- The response time of each service shows on phones again.
- Pull to refresh works on phones again.
- The two buttons on the "Can't reach the server" page have the same height.
- Saving a service, incident or maintenance keeps the form as you saved it, instead of showing the old values (like the check type going back to HTTP) until you refresh.
- An incident or maintenance whose services were all deleted no longer shows an empty "Affected services" row.

## 0.31.1

### Changes

- A Docker container whose health check is still starting is waited for instead of counted as down: no result, no downtime and no message until Docker calls it healthy or unhealthy.

## 0.31.0

### New

- **Docker container checks** without fiddling: start the read-only Docker proxy with `docker compose --profile docker up -d` and pick the container from a list. Add other servers under **Settings → Docker** and test them there. The proxy is in the new `docker-compose.yml`, so download that again to use it.
- More check types: **Ping**, **Docker container**, **PostgreSQL**, **MySQL or MariaDB**, **Redis**, **Minecraft Java**, **Minecraft Bedrock** and **Source games** (CS2, Rust, Garry's Mod and more). The database checks speak a little of the real protocol without a password, so a database that hangs is down even when its port is open. Leave out the port and the usual one is used.
- **Slow response warnings**: when a service answers much slower than usual (100% by default, change it under **Settings → Monitoring**), you get one message on Discord, by email and in the panel, and the status page shows a notice. Services that turn slow at the same moment share one message, named by group or **All**. A second message follows when they are back to normal.
- **Uptime history** under **Incidents → Uptime**, also linked above Live Status: a calendar per month for each service, with the same colours and details as the bars, going back further than 60 days.
- The panel dashboard has a status card and four tiles: services up, average response time, incidents and downtime.

### Changes

- Live Status on the status page is one card with a row per group, like other status pages: open a group to see its services with their uptime and bars.
- Status icons are outline icons in the status colour everywhere: timelines, notices, toasts, the panel lists and the uptime tooltips. Notices on the status page lead with the incident or maintenance title.
- The panel lists of incidents and maintenance name the group, or **All**, instead of every service.
- **Check all now** can be used once every 30 seconds.
- The response time graphs in the panel use the accent colour, like the status page.
- **Powered by** always shows the AeroStat logo, and sits a little further from the time zone picker.
- Borders of cards inside panels are easier to see, in light and dark mode. Rows, cards and the account button no longer get a blue border on hover.
- Links on the status page and the "Back to overview" links use the same style as in the panel.
- The incident, maintenance and uptime history pages have a centred heading with a shorter month range.

### Fixes

- Scrolling past the top of a page no longer drags the whole page and top bar along.

## 0.30.1

### Changes

- When you pick affected services, each group's services sit indented under the group, like the permissions on a role. Ticking the group ticks all of them.

## 0.30.0

### New

- The status page shows a **Response time** graph under Live Status: the average response time of all services or one service, for the last day, week or month. Hover or tap the line to see the time and value. Only checks that were up count.
- **Past incidents** on the status page: the last 7 days, each day with its incidents or "No incidents reported".
- A page that doesn't exist shows a clear "Page not found" page with a way back, on the status page and in the panel.

### Changes

- Minor and major incidents are both yellow, only critical is red: in the uptime bars, badges, notices, panel notifications, Discord, emails and link previews.
- Discord and email notifications name the group, or **All**, when a whole group or every service is affected, like the status page.
- Status icons are a full coloured circle with a white icon everywhere: the timelines, the notices, the panel dashboard and the incident and maintenance lists.
- The panel's incident and maintenance lists show the same status icons as the timeline, and the dashboard icons are centred in their row.
- In the uptime bar tooltips an incident day shows an exclamation mark instead of a cross.
- Cards in the panel no longer get a blue border on hover.

### Fixes

- The exclamation mark in the timeline is centred in Firefox at 100% zoom.
- The logo and favicon hint reads "Using the default." with a full stop.

## 0.29.0

### New

- Panel notifications pop up at the bottom right while you use the panel, instead of collecting in a bell. Notifications that came in while you were away show when you open the panel: the newest three and how many more there were. **Show notifications in the panel** on your profile turns them off.
- When you create an incident or maintenance, tick a whole group or **Select all**. The status page then shows the group name, or **All**, instead of every service.

### Changes

- Colours follow the severity everywhere, also on Discord, in emails and in link previews: minor is yellow, major orange and only critical red. Planned maintenance is yellow, maintenance in progress blue.
- A service that is down while its maintenance is in progress shows **Maintenance** in blue instead of red: on the status page, in its group, in its uptime bar and on the panel dashboard.
- The incident and maintenance timelines on the status page show an icon per status: an alert or wrench while it runs, a clock when planned, a check when done and a cross when cancelled. The icons are centred on the line.
- The panel looks more like Paymenter: a wider sidebar without a border, larger menu text, bolder table headers and links. In light mode the top bar, sidebar and cards are light grey on a white page.
- Separators use a comma instead of a dot.
- The logs no longer have a Pause button; they always stay live.
- On a phone, holding a response time graph on the dashboard shows the value instead of selecting text.

## 0.28.3

### Fixes

- The users table stays a table on a phone and scrolls sideways, like the activity log, instead of turning into cards that pushed the page wider than the screen.
- The last sign-in date has room again and no longer runs into the Edit button.

## 0.28.2

### Fixes

- The Admin, Owner, You, Suspended and role badges, Current in the version history and the accent colour preview have the new badge look.
- The users table fits between 760 and 1100 pixels wide again; the Edit button no longer falls off the right edge.

## 0.28.1

### Changes

- Incident badges, notices and icons follow the severity, the same in the panel and on the status page: minor is yellow, major orange and only critical red. Resolved is green.
- Maintenance is blue while planned or in progress, green when completed and grey when cancelled.
- Badges have the new look: slightly rounded, with a soft background and border in their colour.
- Incident titles on the status page are plain text again instead of always orange.
- New screenshots in the README.

## 0.28.0

### Changes

- The panel has a new look: a top bar with the status page link, theme and an account menu, and a sidebar with groups you can fold away (Status page, People, System). On a phone the sidebar slides in from the menu button.
- Bigger text, fields and buttons, rounder cards, and tab bars for Settings, System, Profile and the Activity filters.
- The status page uses the same colours, with rounder cards and the Status, Incidents, Maintenance and Contact links as a tab bar.
- Your accent colour from Settings is still used for buttons, links and the active tab.

## 0.27.3

### New

- Every service on the status page shows the response time of its last check next to its status, like "Operational · 102 ms".
- Hovering a day in the uptime bars shows that day's average response time. Days from before the update get it too, since the backend rebuilds the history when it starts.

## 0.27.2

### Changes

- The footer of the status page says "Powered by AeroStat" with a link to aerostatus.nl, instead of repeating the site name.
- `COMPOSE_PROFILES=postgres` in `.env` starts the bundled Postgres, so `docker compose pull && docker compose up -d` (the update command the panel copies) also updates Postgres. Leave it empty when you use your own Postgres.

### Updating

Using the Postgres that comes with AeroStat? Add this line to your `.env`, or `docker compose pull` keeps skipping the Postgres image:

```ini
COMPOSE_PROFILES=postgres
```

## 0.27.1

### Changes

- The documentation moved to [docs.aerostatus.nl](https://docs.aerostatus.nl). The README is shorter and links to it, and the Help page in the panel has a Docs link.
- The `.env.example` in the root of the repository is for development; installing with Docker uses `deploy/.env.example` as before.

## 0.27.0

### Changes

- Admin is now a switch on the user instead of a role. Admins have full access and get the crown in the users list; roles only hold permissions.
- On update, everyone who had a super user role becomes an admin. A super user role without permissions is removed, roles with permissions stay.

### New

- Suspend a user from their user page: they are signed out right away, can't sign in and get no notifications. Only the owner can suspend an admin, and nobody can suspend themselves or the owner.
- `unsuspend` in the CLI lets a suspended account sign in again, and `users` shows who is suspended.
- `create-admin` for an existing account also lifts a suspension.
