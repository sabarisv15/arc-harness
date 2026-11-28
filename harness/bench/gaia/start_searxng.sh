#!/bin/bash
# SearXNG on 127.0.0.1:8888 as its own user (D:\wsl\searxng_install.sh layout), for the harness web_search tool
sudo -u searxng -H bash -c 'cd /usr/local/searxng/searxng-src && SEARXNG_SETTINGS_PATH=/etc/searxng/settings.yml nohup /usr/local/searxng/searx-pyenv/bin/python -m searx.webapp > /tmp/searxng.log 2>&1 &'
for i in $(seq 1 30); do
  curl -s "http://127.0.0.1:8888/search?q=test&format=json" | grep -q '"results"' && { echo "searxng up"; exit 0; }
  sleep 2
done
echo "searxng NOT up"; tail -20 /tmp/searxng.log; exit 1
