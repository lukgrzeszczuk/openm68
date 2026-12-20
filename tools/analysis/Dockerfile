# Static-analysis environment for studying the mouse firmware.
# Run it with --network none and mount firmware read-only.
FROM python:3.13-slim
RUN pip install --no-cache-dir capstone==5.0.9 pefile==2024.8.26
WORKDIR /work
