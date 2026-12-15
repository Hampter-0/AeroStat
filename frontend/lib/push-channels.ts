export interface PushView {
  kind: string
  configured: boolean
  values: Record<string, string>
  secrets_set: string[]
}

export interface PushField {
  id: string
  label: string
  placeholder: string
  hint: string
  secret: boolean
}

export interface PushChannel {
  kind: string
  name: string
  category: string
  description: string
  intro: string
  fields: PushField[]
}

export const PUSH_CHANNELS: PushChannel[] = [
  {
    kind: 'telegram',
    name: 'Telegram',
    category: 'chat',
    description: 'Send messages to a Telegram group, channel or chat through your own bot.',
    intro: 'Create a bot with @BotFather, add it to your group or channel and send it one message.',
    fields: [
      { id: 'bot_token', label: 'Bot token', placeholder: '123456789:AAE…', hint: 'BotFather gives it after /newbot.', secret: true },
      { id: 'chat_id', label: 'Chat ID', placeholder: '-1001234567890', hint: 'The group, channel or person that gets the messages. Groups and channels start with -100.', secret: false },
      { id: 'thread_id', label: 'Topic ID (optional)', placeholder: '42', hint: 'Only for groups with topics.', secret: false },
    ],
  },
  {
    kind: 'teams',
    name: 'Microsoft Teams',
    category: 'chat',
    description: 'Post messages in a Teams channel through a Workflows webhook.',
    intro: 'In the Teams channel, open Workflows and pick "Post to a channel when a webhook request is received". Copy the URL it shows at the end.',
    fields: [{ id: 'webhook_url', label: 'Workflow URL', placeholder: 'https://….logic.azure.com/workflows/…', hint: 'The URL of the workflow. It works as a password, so it is never shown again.', secret: true }],
  },
  {
    kind: 'matrix',
    name: 'Matrix',
    category: 'chat',
    description: 'Post messages in a Matrix room, on matrix.org or your own homeserver.',
    intro: 'Use a separate account for AeroStat. Invite it to the room, then copy its access token from Settings → Help & About.',
    fields: [
      { id: 'homeserver_url', label: 'Homeserver', placeholder: 'https://matrix.org', hint: 'The server of the bot account.', secret: false },
      { id: 'room_id', label: 'Room ID', placeholder: '!abc123:matrix.org', hint: 'Room settings → Advanced.', secret: false },
      { id: 'access_token', label: 'Access token', placeholder: 'syt_…', hint: 'The access token of the bot account.', secret: true },
    ],
  },
  {
    kind: 'signal',
    name: 'Signal',
    category: 'chat',
    description: 'Send Signal messages through a signal-cli REST API that you run yourself.',
    intro: 'Signal has no official API. Run the signal-cli-rest-api container next to AeroStat and link a phone number to it.',
    fields: [
      { id: 'api_url', label: 'signal-cli REST API', placeholder: 'http://signal-api:8080', hint: 'The address of your signal-cli-rest-api container.', secret: false },
      { id: 'number', label: 'Sender number', placeholder: '+31612345678', hint: 'The number linked to signal-cli, with the country code.', secret: false },
      { id: 'recipients', label: 'Recipients', placeholder: '+31612345678, group.abc…', hint: 'Phone numbers or group IDs, split by commas.', secret: false },
    ],
  },
  {
    kind: 'ntfy',
    name: 'ntfy',
    category: 'push',
    description: 'Push notifications to your phone through ntfy.sh or your own ntfy server.',
    intro: 'Pick a topic name that is hard to guess and subscribe to it in the ntfy app.',
    fields: [
      { id: 'server_url', label: 'Server (optional)', placeholder: 'https://ntfy.sh', hint: 'Leave empty for ntfy.sh, or fill in your own server.', secret: false },
      { id: 'topic', label: 'Topic', placeholder: 'aerostat-alerts-x7k2', hint: 'Letters, numbers, - and _.', secret: false },
      { id: 'access_token', label: 'Access token (optional)', placeholder: 'tk_…', hint: 'Only for a topic that needs a login.', secret: true },
    ],
  },
  {
    kind: 'gotify',
    name: 'Gotify',
    category: 'push',
    description: 'Push notifications through your own Gotify server.',
    intro: 'In Gotify, open Apps → Create application and copy the token of the new app.',
    fields: [
      { id: 'server_url', label: 'Server', placeholder: 'https://gotify.example.com', hint: 'The address of your Gotify server.', secret: false },
      { id: 'app_token', label: 'App token', placeholder: 'AbC1dEf2…', hint: 'The token of the application.', secret: true },
    ],
  },
  {
    kind: 'pushover',
    name: 'Pushover',
    category: 'push',
    description: 'Push notifications to your phone and desktop with Pushover.',
    intro: 'Your user key is on the Pushover dashboard. Create an application there for the API token.',
    fields: [
      { id: 'user_key', label: 'User key', placeholder: 'u…', hint: 'Your user key or a group key.', secret: true },
      { id: 'app_token', label: 'API token', placeholder: 'a…', hint: 'The API token of your application.', secret: true },
      { id: 'device', label: 'Device (optional)', placeholder: 'phone', hint: 'Leave empty to send to all your devices.', secret: false },
    ],
  },
  {
    kind: 'pagerduty',
    name: 'PagerDuty',
    category: 'push',
    description: 'Page your on-call team when a service goes down, and resolve the alert when it is back.',
    intro: 'In PagerDuty, open a service, go to Integrations and add Events API V2. Copy its integration key. Only down, up and incident messages go to PagerDuty.',
    fields: [
      { id: 'routing_key', label: 'Integration key', placeholder: 'R0123456789abcdef…', hint: 'The Events API V2 integration key of the service.', secret: true },
    ],
  },
]

export function pushName(kind: string): string {
  const found = PUSH_CHANNELS.find(function (channel) {
    return channel.kind === kind
  })
  if (found) {
    return found.name
  }
  return kind
}
