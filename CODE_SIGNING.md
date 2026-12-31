# Code signing

Status: not signed by a public certificate authority yet.

Until then Windows shows "Unknown publisher". Compare the SHA256 sum of the setup with the one on the release page before you run it.

Every file of a release also has a signed proof from GitHub that it was built from this repository. Check it with the GitHub command line:

```
gh attestation verify <file> -R meppro12/nas-monitor
```

## Code signing policy

Planned after the first public release: free code signing provided by SignPath.io, certificate by SignPath Foundation. The published setup is then built from this repository by the workflow in `.github/workflows`, and every release is approved by hand.

What the program sends and keeps: [PRIVACY.md](PRIVACY.md).

Role: Mohamed El Kharraz, author, reviewer and approver.
