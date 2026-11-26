# Public repository

[`bhrugu-setlur/droop`](https://github.com/bhrugu-setlur/droop) is public. It
holds export commits of `main` without the 83 copied SKY130 files listed in
[SKY130 files](../sky130-files.md). The full history and every branch stay in
the private `bhrugu-setlur/droop-archive` (`origin`), because that history holds
the copies, including a Liberty file whose licence is unsettled.

Never push `main`, another branch or this repository's history to the public
repository. An export is one new commit whose tree is `main`'s without the
copies and whose parent is the previous export. Its author is the GitHub
no-reply address, so no personal email is published.

```sh
public=https://github.com/bhrugu-setlur/droop.git
git fetch "$public" main
export GIT_INDEX_FILE="$(mktemp -d)/index"
git read-tree main
git rm -r -q --cached -- ':(glob)docs/benchmarks/results/**/data/sources/**' fixtures/cell-char/hd/cells
tree=$(git write-tree)
unset GIT_INDEX_FILE
git ls-tree -r --name-only "$tree" | grep '\.lib$'   # must print nothing
git grep -l -I 'SkyWater PDK Authors' "$tree" -- ':!docs/development/public-repository.md'   # must print nothing
name='Bhrugu Setlur'; email=230176156+bhrugu-setlur@users.noreply.github.com
commit=$(GIT_AUTHOR_NAME="$name" GIT_AUTHOR_EMAIL="$email" \
  GIT_COMMITTER_NAME="$name" GIT_COMMITTER_EMAIL="$email" \
  git commit-tree "$tree" -p FETCH_HEAD -m 'Update from main')
git push "$public" "$commit:refs/heads/main"
```

Before pushing, check the commit out in a spare worktree and run
`tools/check full`. The local branch `public-release` points at the first export.
