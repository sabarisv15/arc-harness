FROM python:3.12-slim
# 2026-11-07 (audit F13): python-multipart (uploads), truststore and Pillow were missing; wkhtmltopdf is not packaged
# on Debian bookworm, LibreOffice does the HTML -> PDF work (skills/pdf-report)
RUN apt-get update && apt-get install -y --no-install-recommends bubblewrap poppler-utils git fonts-noto-core \
    fonts-noto-tamil libreoffice-core libreoffice-writer libreoffice-impress libreoffice-calc && rm -rf /var/lib/apt/lists/*
WORKDIR /app
COPY . /app
RUN pip install --no-cache-dir -r requirements.txt pdfplumber Pillow
ENV ARCNAVE_CONFIG=/app/config.yaml
# bwrap inside a container needs user namespaces: run with --privileged or --cap-add SYS_ADMIN --security-opt seccomp=unconfined
CMD ["python3","-m","harness.api"]
