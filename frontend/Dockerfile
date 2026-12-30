FROM node:24-bookworm-slim AS build
WORKDIR /src
COPY frontend/package*.json ./
RUN npm ci --no-audit --no-fund
COPY frontend/ ./
RUN npm run build

FROM nginx:stable-alpine
RUN rm -f /usr/share/nginx/html/*.html
COPY --from=build /src/dist/ /usr/share/nginx/html/
COPY deploy/nginx.conf /etc/nginx/site.template
COPY deploy/start-web.sh /start-web.sh
USER 101:101
ENTRYPOINT ["sh", "/start-web.sh"]
