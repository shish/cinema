FROM node:26 AS base
COPY package.json package-lock.json /app/
WORKDIR /app
RUN npm install
COPY . /app

FROM base AS test
RUN npm run test

FROM base AS production
RUN npm run build
EXPOSE 3000
ENV CINEMA_BACKEND=http://backend:2001
CMD ["npm", "run", "preview", "--", "--host", "0.0.0.0"]
