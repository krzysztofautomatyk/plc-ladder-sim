# Privacy

The application has no account, no advertising and no statistics. Its makers get nothing from it.

| Data | Where it stays | When it leaves the computer |
| --- | --- | --- |
| Projects, tags, plant pictures | files on this computer | when you send a project to GitHub or give the file to somebody |
| Audit trail | a file on this computer; it says `operator`, not who | never |
| Log and crashes | files on this computer | when you send the package of **Help → Save diagnostics…** yourself |
| Key for the seal of the audit trail (Windows) | Credential Manager, a random number | never |
| GitHub token | keychain of the system | only to `github.com` and `api.github.com` |
| Token of an AI client | only its hash is kept | never |

**Check for updates.** The application asks GitHub for the newest version at the start and every six hours. GitHub sees the IP address, as with any page. Switch it off
in **Help → Check for updates**, or for the whole computer in the [policy](DEPLOYMENT.md#switching-things-off-for-everyone).

**AI clients.** A client that you connect over MCP reads what you gave it access to, and passes it on to the company behind it. That is between you and that company.
The server is off until you start it.

**To delete everything:** uninstall, remove the [folders](DEPLOYMENT.md#where-the-data-is), and sign out of GitHub in the application first.
