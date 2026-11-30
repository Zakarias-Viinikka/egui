# todo
Last updated: 2026-11-16

## retry needs an ID so it is not gated to the last review
retry needs to be reworked so that retry says "retry by running
retry ID" so that retries are not gated to the last review. That
way I can work on two projects at once and retry doesn't break.

## CSS class rename does not reach HTML class attributes
`astgrep rename` renames a class name inside .css files and a tag name
inside .html files, but renaming a class in CSS leaves `class="foo"`
in HTML untouched. The rule that would match the attribute value
correctly needs more work than the tree-sitter query shape allows;
see the git log around the astgrep extension.

## move rg and cat to zapgui


##mv should be able to move directories. and if it does it should show me a tree of "this is everything that gets moved"