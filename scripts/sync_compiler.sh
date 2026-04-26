#!/bin/bash

# Script to sync zeroclaw_compiler branch with main
# Usage: ./scripts/sync_compiler.sh

set -e

echo "Fetching updates from origin..."
git fetch origin main

echo "Merging main into zeroclaw_compiler..."
# Ensure we are on the correct branch
CURRENT_BRANCH=$(git rev-parse --abbrev-ref HEAD)
if [ "$CURRENT_BRANCH" != "zeroclaw_compiler" ]; then
    echo "Switching to zeroclaw_compiler branch..."
    git checkout zeroclaw_compiler
fi

git merge origin/main --no-edit

echo "Sync complete!"
