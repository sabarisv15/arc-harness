FROM python:3.12-slim
RUN apt-get update && apt-get install -y --no-install-recommends bubblewrap poppler-utils git fonts-noto-core wkhtmltopdf && rm -rf /var/lib/apt/lists/*
WORKDIR /app
COPY . /app
RUN pip install --no-cache-dir starlette uvicorn pyyaml sse-starlette httpx python-docx openpyxl python-pptx matplotlib
ENV ARCNAVE_CONFIG=/app/config.yaml
CMD ["python3","-m","harness.api"]
